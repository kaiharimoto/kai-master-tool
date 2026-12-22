//! `core/ai/brain/StarterRole.kt`: a card entry's role measured by the Mapper's starter table: what the card reaches alone
//! and beside each partner. A role the table does not settle cannot be checked, and neither can a contradiction while a
//! card of the deck is not written: the table reaches only what is written.
//!
//! Kotlin reads the table from its kept file (`StarterRun`, the Mapper's store); only what a role is read from is here
//! ([`Table`]).
//!
//! Parity lane: `ai-line-check`.

use std::sync::LazyLock;

use crate::ai::double_to_int;
use crate::ai::playbook::playbook::Play;
use crate::duel::mapper::starter_table::Row;
use crate::kotlin::{self, regex::Regex};

use super::brain_items::BrainState;
use super::card_check::Reading;

/// `Role`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// `BEST_STARTER`.
    BestStarter,
    /// `STARTER`.
    Starter,
    /// `EXTENDER`.
    Extender,
    /// `BRICK`.
    Brick,
}

impl Role {
    /// `word`.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::BestStarter => "its best starter",
            Self::Starter => "a starter",
            Self::Extender => "an extender",
            Self::Brick => "a brick",
        }
    }
}

/// What a starter table says of a card's role: its rows, whether it was stopped before every starter was mapped, and
/// whether it mapped pairs.
#[derive(Debug, Clone, Copy)]
pub struct Table<'a> {
    /// `rows`.
    pub rows: &'a [Row],
    /// `stopped`.
    pub stopped: bool,
    /// `pairs`.
    pub pairs: bool,
}

/// `StarterRole.claimed(p)`: the role `p`'s words claim for its card, the strongest first.
#[must_use]
pub fn claimed(p: &Play) -> Option<Role> {
    static ROLES: LazyLock<Vec<(Regex, Role)>> = LazyLock::new(|| {
        let any = |words: &[&str]| format!(r"\b({})\b", words.join("|"));
        let brick = ["brick", "bricks", "dead alone", "not a starter", "does nothing alone", "never starts"];
        let starter =
            ["starter", "starters", "one-card combo", "starts the deck", "starts the combo", "starts our combo"];
        vec![
            (Regex::new(&any(&brick), false), Role::Brick),
            (Regex::new(r"\bbest (one[- ]card )?starter\b", false), Role::BestStarter),
            (Regex::new(&any(&["extender", "extenders"]), false), Role::Extender),
            (Regex::new(&any(&starter), false), Role::Starter),
        ]
    });
    let words = kotlin::lowercase(&format!("{} {}", p.title, p.body));
    ROLES.iter().find(|(says, _)| says.contains_match_in(&words)).map(|(_, role)| *role)
}

/// `StarterRole.measure(card, role, table, name, unwritten)`: `card` as `table` maps it, against `role`; none when the
/// table stopped before it.
#[must_use]
pub fn measure(
    card: i32,
    role: Role,
    table: Table<'_>,
    name: &dyn Fn(i32) -> String,
    unwritten: &[String],
) -> Option<Reading> {
    let r = read(card, role, table, name)?;
    if r.state != BrainState::Contradicted || unwritten.is_empty() {
        return Some(r);
    }
    let few = unwritten.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    let more = if unwritten.len() > 3 { ", …" } else { "" };
    let are = if unwritten.len() == 1 { "is" } else { "are" };
    let why = format!(
        "on the written effects, {}; {} of the deck's cards {are} not written yet ({few}{more})",
        r.why,
        unwritten.len()
    );
    Some(Reading::new(BrainState::Uncheckable, why))
}

fn read(card: i32, role: Role, table: Table<'_>, name: &dyn Fn(i32) -> String) -> Option<Reading> {
    let measured = |why: String| Some(Reading::new(BrainState::Measured, why));
    let unsettled = |why: &str| Some(Reading::new(BrainState::Uncheckable, why));
    let contradicted = |why: String| Some(Reading::new(BrainState::Contradicted, why));
    let Some(alone) = table.rows.iter().find(|r| r.cards == [card]) else {
        if table.stopped {
            return None;
        }
        return unsettled(&format!(
            "{} is not a card the starter table maps: no trusted effect starts with it",
            name(card)
        ));
    };
    let pairs: Vec<&Row> = table.rows.iter().filter(|r| r.cards.len() == 2 && r.cards.contains(&card)).collect();
    let partners: Vec<&Row> = pairs.iter().copied().filter(|r| !r.together.is_empty()).collect();
    let extends = || extends(&partners, card, name);
    let boards = if alone.ends.len() == 1 { "board" } else { "boards" };
    let reaches =
        format!("alone it reaches {} {boards} ({} % to open)", alone.ends.len(), double_to_int(alone.odds * 100.0));
    // A map cut short proves only what it found: no board found is no finding.
    match role {
        Role::Starter if !alone.ends.is_empty() => measured(format!("a starter: {reaches}")),
        Role::Starter if !alone.complete => unsettled("its map was cut short before a board"),
        Role::Starter => contradicted(format!("alone it reaches no board{}", extends())),
        Role::BestStarter => Some(best(card, table, &reaches, name)),
        Role::Extender if !partners.is_empty() => measured(format!("an extender{}", extends())),
        Role::Extender if !table.pairs => unsettled("the starter table was mapped without pairs"),
        Role::Extender if pairs.iter().any(|r| !r.complete) => unsettled("a pair with it was cut short"),
        Role::Extender => contradicted("no partner reaches a board with it that neither reaches alone".to_string()),
        Role::Brick if !alone.ends.is_empty() => contradicted(format!("not a brick: {reaches}")),
        Role::Brick if !alone.complete => unsettled("its map was cut short"),
        Role::Brick if !partners.is_empty() => contradicted(format!("alone it reaches no board, but{}", extends())),
        Role::Brick => {
            let nor = if table.pairs { ", nor with any partner" } else { "" };
            measured(format!("alone it reaches no board{nor}"))
        }
    }
}

/// "Best" by the table's own measure: the most boards reached alone of any one card.
fn best(card: i32, table: Table<'_>, reaches: &str, name: &dyn Fn(i32) -> String) -> Reading {
    let ones: Vec<&Row> = table.rows.iter().filter(|r| r.cards.len() == 1).collect();
    if table.stopped || ones.iter().any(|r| !r.complete) {
        let why = "the starter table is not whole: map its starters to the end to compare them";
        return Reading::new(BrainState::Uncheckable, why);
    }
    let most = ones.iter().map(|r| r.ends.len()).max().unwrap_or(0);
    let leaders: Vec<i32> = ones.iter().filter(|r| r.ends.len() == most).map(|r| r.cards[0]).collect();
    if most == 0 {
        return Reading::new(BrainState::Contradicted, "no card reaches a board alone");
    }
    if !leaders.contains(&card) {
        let why = format!("{reaches}; {} reaches {most}", name(leaders[0]));
        return Reading::new(BrainState::Contradicted, why);
    }
    let others: Vec<String> = leaders.iter().filter(|c| **c != card).map(|c| name(*c)).collect();
    let tied = if leaders.len() > 1 { format!(" (tied with {})", others.join(", ")) } else { String::new() };
    Reading::new(BrainState::Measured, format!("{reaches}, the most of any one card{tied}"))
}

fn extends(partners: &[&Row], card: i32, name: &dyn Fn(i32) -> String) -> String {
    if partners.is_empty() {
        return String::new();
    }
    let mut top = partners.to_vec();
    top.sort_by_key(|r| std::cmp::Reverse(r.together.len()));
    let partner = |r: &Row| r.cards.iter().copied().find(|c| *c != card).unwrap_or(card);
    let said: Vec<String> =
        top.iter().take(3).map(|r| format!("{} ({} new)", name(partner(r)), r.together.len())).collect();
    let more = if partners.len() > 3 { format!(" and {} more", partners.len() - 3) } else { String::new() };
    format!(" with {}{more}", said.join(", "))
}
