//! `core/ai/brain/insight/Miners.kt`: pure counting over what the person logged and what the brain holds. Each miner
//! yields candidates; none decides anything, and no game Ai logged is counted.
//!
//! Parity lane: `ai-insight`.

use crate::ai::brain::brain_items::{BrainItem, BrainState};
use crate::ai::{count, distinct, double_to_int, take};
use crate::kotlin;
use crate::kotlinx_class;
use crate::prep::matchup_ledger;
use crate::prep::prep_model::{BY_AI, LOSS, WIN};
use crate::stored::generated::TestGame;

kotlinx_class! {
    /// `Candidate`: a pattern the app found by counting: its words, its counts and what it was read from. The app's
    /// finding, never a check of any entry.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Candidate {
        /// Stable for the same pattern on the same data: `loss:<card>`, `contradicted:<item>`.
        "id" => pub id: String,
        /// The miner that found it.
        "miner" => pub miner: String,
        /// Its words.
        "words" => pub words: String,
        /// The pattern's count.
        "k" => pub k: i32 = 0,
        /// Its base.
        "n" => pub n: i32 = 0,
        /// The card it is about, 0 for none.
        "card" => pub card: i32 = 0,
        /// What it was read from.
        "refs" => pub refs: Vec<String> = Vec::new(),
    }
}

/// `Miners.LOSSES`.
pub const LOSSES: &str = "losses by card";
/// `Miners.CONTRADICTED`.
pub const CONTRADICTED: &str = "disagreements";
/// `Miners.MISPLAYS`.
pub const MISPLAYS: &str = "misplays";
/// `Miners.DEAD_ENDS`.
pub const DEAD_ENDS: &str = "dead ends";
/// `Miners.SHOOTOUT`.
pub const SHOOTOUT: &str = "Shootout";
/// `Miners.MIN_GAMES`: the games with a card before its loss rate is a pattern.
pub const MIN_GAMES: usize = 5;
/// `Miners.MARGIN`: by how much a card's loss rate must exceed the deck's.
pub const MARGIN: f64 = 0.15;
/// `Miners.MIN_MISPLAYS`: the misplays in a cluster before it is a pattern.
pub const MIN_MISPLAYS: usize = 5;

/// `Miners.counted(games, deck)`: the person's games of a deck: against people, never one Ai logged, never a draw.
#[must_use]
pub fn counted<'a>(games: &'a [TestGame], deck: &str) -> Vec<&'a TestGame> {
    let counts = |g: &&TestGame| {
        g.deck_id.as_deref() == Some(deck)
            && matchup_ledger::people(g)
            && g.by.as_deref() != Some(BY_AI)
            && (g.result == WIN || g.result == LOSS)
    };
    games.iter().filter(counts).collect()
}

/// `Miners.cardsOf(g)`: the opening hand where the Duel page kept one, else the game's key cards; each once.
#[must_use]
pub fn cards_of(g: &TestGame) -> Vec<i32> {
    distinct(g.opening.as_ref().unwrap_or(&g.key_cards).iter().copied())
}

fn whole(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// The highest rate first, the order they were found in among equals.
fn by_rate(mut of: Vec<Candidate>) -> Vec<Candidate> {
    let rate = |c: &Candidate| f64::from(c.k) / f64::from(c.n);
    of.sort_by(|a, b| rate(b).total_cmp(&rate(a)));
    of
}

/// `Miners.lossesByCard(games, deck, name)`: cards whose games were lost more often than the deck's.
#[must_use]
pub fn losses_by_card(games: &[TestGame], deck: &str, name: &dyn Fn(i32) -> String) -> Vec<Candidate> {
    let mine = counted(games, deck);
    if mine.is_empty() {
        return Vec::new();
    }
    let lost = |of: &[&TestGame]| of.iter().filter(|g| g.result == LOSS).count();
    let base = count(lost(&mine)) / count(mine.len());
    let found = |c: i32| {
        let with: Vec<&TestGame> = mine.iter().copied().filter(|g| cards_of(g).contains(&c)).collect();
        let lost = lost(&with);
        if with.len() < MIN_GAMES || count(lost) / count(with.len()) < base + MARGIN {
            return None;
        }
        Some(Candidate {
            id: format!("loss:{c}"),
            miner: LOSSES.to_string(),
            words: format!(
                "Games with {} were lost {lost} of {} (the deck: {} of {}), in your games.",
                name(c),
                with.len(),
                pct(base),
                mine.len()
            ),
            k: whole(lost),
            n: whole(with.len()),
            card: c,
            refs: with.iter().map(|g| g.id.clone()).collect(),
        })
    };
    by_rate(distinct(mine.iter().flat_map(|g| cards_of(g))).into_iter().filter_map(found).collect())
}

/// `Miners.disagreements(items)`: entries a run contradicts, said as disagreements to look into.
#[must_use]
pub fn disagreements(items: &[BrainItem]) -> Vec<Candidate> {
    let one = |i: &BrainItem| Candidate {
        id: format!("contradicted:{}", i.id),
        miner: CONTRADICTED.to_string(),
        words: format!("“{}” ({}) is contradicted: {}.", i.title, i.id, i.why),
        k: 0,
        n: 0,
        card: 0,
        refs: vec![i.id.clone()],
    };
    items.iter().filter(|i| i.state == BrainState::Contradicted).map(one).collect()
}

/// `Miners.Decision`: one of the person's judged decisions, from their reviews.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    /// Its phase.
    pub phase: String,
    /// The opponent's deck.
    pub against: String,
    /// Its mark, none when the search found it fine.
    pub mark: Option<String>,
    /// Where it is.
    pub ref_: String,
}

impl Decision {
    fn bad(&self) -> bool {
        matches!(self.mark.as_deref(), Some("MISTAKE" | "BLUNDER"))
    }
}

/// `Miners.misplays(decisions)`: where the person's mistakes and blunders cluster, by phase and by opponent.
#[must_use]
pub fn misplays(decisions: &[Decision]) -> Vec<Candidate> {
    if decisions.is_empty() {
        return Vec::new();
    }
    let base = count(decisions.iter().filter(|d| d.bad()).count()) / count(decisions.len());
    let keys = distinct(decisions.iter().map(|d| (d.phase.clone(), d.against.clone())));
    let found = |(phase, against): (String, String)| {
        if kotlin::is_blank(&phase) || kotlin::is_blank(&against) {
            return None;
        }
        let of: Vec<&Decision> = decisions.iter().filter(|d| d.phase == phase && d.against == against).collect();
        let bad: Vec<&Decision> = of.iter().copied().filter(|d| d.bad()).collect();
        if bad.len() < MIN_MISPLAYS || count(bad.len()) / count(of.len()) < base + MARGIN {
            return None;
        }
        Some(Candidate {
            id: format!("misplay:{}:{}", slug(&phase), slug(&against)),
            miner: MISPLAYS.to_string(),
            words: format!(
                "Mistakes cluster in the {} against {}: {} of {} judged decisions (overall {} of {}), in your reviewed \
                 duels.",
                kotlin::trim(&phase),
                kotlin::trim(&against),
                bad.len(),
                of.len(),
                pct(base),
                decisions.len()
            ),
            k: whole(bad.len()),
            n: whole(of.len()),
            card: 0,
            refs: distinct(bad.iter().map(|d| d.ref_.clone())).into_iter().take(20).collect(),
        })
    };
    by_rate(keys.into_iter().filter_map(found).collect())
}

/// `Miners.Hand`: one goldfish hand: its cards, and whether its search found no line to the target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hand {
    /// Its cards.
    pub cards: Vec<i32>,
    /// Whether its search found no line.
    pub no_line: bool,
    /// Where it is.
    pub ref_: String,
}

/// `Miners.deadEnds(hands, name)`: cards whose hands reach no board more often than the deck's.
#[must_use]
pub fn dead_ends(hands: &[Hand], name: &dyn Fn(i32) -> String) -> Vec<Candidate> {
    if hands.is_empty() {
        return Vec::new();
    }
    let base = count(hands.iter().filter(|h| h.no_line).count()) / count(hands.len());
    let found = |c: i32| {
        let with: Vec<&Hand> = hands.iter().filter(|h| h.cards.contains(&c)).collect();
        let dead: Vec<&Hand> = with.iter().copied().filter(|h| h.no_line).collect();
        if with.len() < MIN_GAMES || count(dead.len()) / count(with.len()) < base + MARGIN {
            return None;
        }
        Some(Candidate {
            id: format!("deadend:{c}"),
            miner: DEAD_ENDS.to_string(),
            words: format!(
                "Hands with {} reached no board in {} of {} (all hands: {} of {}), in the goldfish runs you kept.",
                name(c),
                dead.len(),
                with.len(),
                pct(base),
                hands.len()
            ),
            k: whole(dead.len()),
            n: whole(with.len()),
            card: c,
            refs: distinct(dead.iter().map(|h| h.ref_.clone())).into_iter().take(20).collect(),
        })
    };
    by_rate(distinct(hands.iter().flat_map(|h| h.cards.iter().copied())).into_iter().filter_map(found).collect())
}

/// `Miners.Lift`: an opening pattern Shootout's fit called, with its line in words and its lift in points.
#[derive(Debug, Clone, PartialEq)]
pub struct Lift {
    /// Its key.
    pub key: String,
    /// Its situation.
    pub stratum: String,
    /// Its words.
    pub words: String,
    /// Its lift.
    pub points: f64,
    /// The hands behind it.
    pub trials: i32,
}

/// `Miners.shootout(lifts)`: Shootout's called lifts, the biggest first.
#[must_use]
pub fn shootout(lifts: &[Lift]) -> Vec<Candidate> {
    let mut sorted: Vec<&Lift> = lifts.iter().collect();
    sorted.sort_by(|a, b| b.points.abs().total_cmp(&a.points.abs()));
    let one = |l: &Lift| Candidate {
        id: format!("shootout:{}:{}", slug(&l.key), slug(&l.stratum)),
        miner: SHOOTOUT.to_string(),
        words: format!("{} (called by Shootout's fit over your rated hands).", l.words),
        k: 0,
        n: l.trials,
        card: 0,
        refs: vec![l.key.clone()],
    };
    sorted.into_iter().map(one).collect()
}

fn slug(s: &str) -> String {
    let lower = kotlin::lowercase(kotlin::trim(s));
    let dashed: String = lower
        .encode_utf16()
        .map(|u| if kotlin::is_letter_or_digit(u) { char::from_u32(u32::from(u)).unwrap_or('-') } else { '-' })
        .collect();
    take(dashed.trim_matches('-'), 40)
}

fn pct(x: f64) -> String {
    format!("{} %", double_to_int(x * 100.0))
}
