//! `core/search/CardLikeness.kt`: cards like this one, and more cards for a role.
//!
//! A card's [`Profile`] is what it does and what it is: its effect kinds, its category and frame or Spell/Trap
//! property, its Level, attribute and race, its archetype, and its text as overlapping runs of words, each run hashed
//! as Kotlin hashes it (`String.hashCode` folded into a `Long`, wrapping). Two profiles are alike by a weighted sum of
//! their parts ([`score`], 0 to 1), added in Kotlin's order. A group is searched by its members: a candidate is as
//! alike as it is, on average, to them. Only cards the rules in force admit are offered ([`Room`]).

use std::collections::{HashMap, HashSet};

use super::effect_kinds::{self, EffectKind};
use crate::deck::deck_rules::DeckRules;
use crate::kotlin;
use crate::model::card::{Card, CardCategory, CardId};

/// `CardLikeness.KINDS`: the effect kinds' weight in [`score`]. The five weights sum to one.
pub const KINDS: f64 = 0.32;
/// `CardLikeness.FORM`: the frame's or property's weight.
pub const FORM: f64 = 0.14;
/// `CardLikeness.STATS`: the Level's, attribute's and race's weight.
pub const STATS: f64 = 0.12;
/// `CardLikeness.ARCHETYPE`: the archetype's weight.
pub const ARCHETYPE: f64 = 0.17;
/// `CardLikeness.TEXT`: the text's weight.
pub const TEXT: f64 = 0.25;

/// `CardLikeness.STOP`: words too common to say what a text does.
const STOP: [&str; 19] = [
    "the", "a", "an", "of", "to", "and", "or", "this", "that", "you", "your", "it", "its", "if", "is", "can", "1",
    "card", "cards",
];

/// `CardLikeness.Profile`: what a card does and what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// Its effect kinds, in [`EffectKind::ENTRIES`]' order.
    pub kinds: Vec<EffectKind>,
    /// Its category.
    pub category: CardCategory,
    /// A monster's frame, or a Spell's or Trap's property, lowered whole.
    pub form: String,
    /// Its Level or Rank, else its Link rating.
    pub level: Option<i32>,
    /// A monster's attribute, by its Kotlin name.
    pub attribute: Option<&'static str>,
    /// A monster's type, lowered whole.
    pub race: Option<String>,
    /// Its archetype lowered whole, none when blank.
    pub archetype: Option<String>,
    /// Its text's runs of words, hashed.
    pub shingles: HashSet<i64>,
    /// Its name, lowered whole.
    pub name: String,
    /// What its text says in quotation marks, as cards print an archetype or a name: each one's words between spaces.
    pub quoted: Vec<String>,
}

/// `CardLikeness.profile`.
#[must_use]
pub fn profile(card: &Card) -> Profile {
    let category = card.category();
    let monster = category == CardCategory::Monster;
    let text = kotlin::lowercase(&card.description);
    Profile {
        kinds: effect_kinds::of(card),
        category,
        form: kotlin::lowercase(if monster { &card.frame_type } else { card.race.as_deref().unwrap_or_default() }),
        level: card.level.or(card.link_value),
        attribute: monster.then(|| card.attribute.name()),
        race: card.race.as_deref().map(kotlin::lowercase).filter(|_| monster),
        archetype: card.archetype.as_deref().map(kotlin::lowercase).filter(|a| !kotlin::is_blank(a)),
        shingles: shingles(&text),
        name: kotlin::lowercase(&card.name),
        // Some of the texts we are sent write two apostrophes for a quotation mark.
        quoted: text.replace("''", "\"").split('"').skip(1).step_by(2).map(spaced).collect(),
    }
}

/// A count as Kotlin's `Int`.
fn int(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}

/// `jaccard`: what two sets share over what they hold between them, `empty` when both are empty.
fn jaccard(shared: usize, a: usize, b: usize, empty: f64) -> f64 {
    if a == 0 && b == 0 {
        return empty;
    }
    let shared = int(shared);
    f64::from(shared) / f64::from(int(a).wrapping_add(int(b)).wrapping_sub(shared))
}

/// `CardLikeness.score`: how alike two cards are, 0 to 1.
#[must_use]
pub fn score(a: &Profile, b: &Profile) -> f64 {
    let same_category = a.category == b.category;
    let kinds = jaccard(
        a.kinds.iter().filter(|kind| b.kinds.contains(kind)).count(),
        a.kinds.len(),
        b.kinds.len(),
        if same_category { 0.5 } else { 0.0 },
    );
    let form = if !same_category {
        0.0
    } else if a.form == b.form {
        1.0
    } else {
        0.4
    };
    let stats = if a.category != CardCategory::Monster || b.category != CardCategory::Monster {
        if same_category { 0.5 } else { 0.0 }
    } else {
        // `abs(a - b)` on Ints: the difference wraps, and the least Int is its own absolute value.
        let near = matches!((a.level, b.level), (Some(x), Some(y)) if x.wrapping_sub(y).wrapping_abs() <= 1);
        let one = |same: bool| if same { 1.0 } else { 0.0 };
        (one(near) + one(a.attribute == b.attribute) + one(a.race == b.race)) / 3.0
    };
    let archetype = match (&a.archetype, &b.archetype) {
        (Some(x), Some(y)) if x == y => 1.0,
        (Some(x), _) if names(b, x) => 0.6,
        (_, Some(y)) if names(a, y) => 0.6,
        _ => 0.0,
    };
    let text = jaccard(a.shingles.intersection(&b.shingles).count(), a.shingles.len(), b.shingles.len(), 0.0);
    KINDS * kinds + FORM * form + STATS * stats + ARCHETYPE * archetype + TEXT * text
}

/// `CardLikeness.Room`: what a candidate may be under the rules in force.
pub struct Room<'a> {
    /// The rules; none admits every card.
    pub rules: Option<&'a DeckRules>,
    /// The day they are read on, `yyyy-MM-dd`.
    pub today: String,
    /// The Genesys points left; none is no cap.
    pub points_left: Option<i32>,
    /// Copies the deck holds, by canonical passcode.
    pub held: HashMap<CardId, i32>,
}

impl Room<'_> {
    /// `admits`: released and not Forbidden, under the points left (a card with none listed costs none), and not
    /// already at its copy limit in the deck.
    #[must_use]
    pub fn admits(&self, card: &Card) -> bool {
        let Some(rules) = self.rules else { return true };
        if rules.standing(card, &self.today).blocked {
            return false;
        }
        if self.points_left.is_some_and(|left| card.genesys_points.unwrap_or(0) > left) {
            return false;
        }
        let held = i64::from(self.held.get(&card.id).copied().unwrap_or(0));
        held < i64::try_from(rules.copy_limit(card)).unwrap_or(i64::MAX)
    }
}

/// `CardLikeness.Like`: a candidate and how alike it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Like<'a> {
    /// The candidate.
    pub card: &'a Card,
    /// Its mean likeness to the targets.
    pub score: f64,
}

/// `CardLikeness.similar`: the cards of `pool` most like `targets`, best first, each scored by its mean likeness to
/// them, the targets and their printings left out and `room` deciding what may be offered; at least `floor`, the
/// first `limit`. Ties keep the pool's order.
#[must_use]
pub fn similar<'a>(targets: &[&Card], pool: &'a [Card], room: &Room<'_>, limit: usize, floor: f64) -> Vec<Like<'a>> {
    if targets.is_empty() {
        return Vec::new();
    }
    let profiles: Vec<Profile> = targets.iter().map(|card| profile(card)).collect();
    let skip: HashSet<CardId> =
        targets.iter().flat_map(|card| std::iter::once(card.id).chain(card.alternate_ids.iter().copied())).collect();
    let count = f64::from(int(profiles.len()));
    let mut likes: Vec<Like<'a>> = pool
        .iter()
        .filter(|card| !skip.contains(&card.id) && room.admits(card))
        .map(|card| {
            let candidate = profile(card);
            let mut sum = 0.0;
            for target in &profiles {
                sum += score(target, &candidate);
            }
            Like { card, score: sum / count }
        })
        .filter(|like| like.score >= floor)
        .collect();
    // Kotlin's `compareValues` on doubles, the larger first: no score here is not a number.
    likes.sort_by(|a, b| b.score.total_cmp(&a.score));
    likes.truncate(limit);
    likes
}

/// Whether `p`'s text names `archetype`, alone or in a card's name.
fn names(p: &Profile, archetype: &str) -> bool {
    let run = spaced(archetype);
    let whole = kotlin::trim(&run);
    // "Loom's Keeper" is a card of the Loom.
    let (its, theirs) = (format!(" {whole}'s "), format!(" {whole}' "));
    !whole.is_empty() && p.quoted.iter().any(|said| [&run, &its, &theirs].into_iter().any(|r| said.contains(r)))
}

/// The words of `lowered`: its runs of `a` to `z`, `0` to `9` and `'`.
fn words(lowered: &str) -> impl Iterator<Item = &str> {
    lowered.split(|c: char| !matches!(c, 'a'..='z' | '0'..='9' | '\'')).filter(|word| !word.is_empty())
}

/// `spaced`: `text`'s words, a space before and after each, so that a run of them is met whole.
fn spaced(text: &str) -> String {
    let lowered = kotlin::lowercase(text);
    format!(" {} ", words(&lowered).collect::<Vec<_>>().join(" "))
}

/// `String.hashCode`: each UTF-16 unit added to 31 times the hash, wrapping.
fn hash_code(text: &str) -> i32 {
    text.encode_utf16().fold(0_i32, |hash, unit| hash.wrapping_mul(31).wrapping_add(i32::from(unit)))
}

/// `CardLikeness.shingles`: the text's runs of three words, hashed (of all its words when it has fewer).
///
/// A word is a run of `a` to `z`, `0` to `9` and `'` in the text lowered whole; the stop words are left out.
#[must_use]
pub fn shingles(text: &str) -> HashSet<i64> {
    let lowered = kotlin::lowercase(text);
    let words: Vec<&str> = words(&lowered).filter(|word| !STOP.contains(word)).collect();
    let n = words.len().min(3);
    if n == 0 {
        return HashSet::new();
    }
    words
        .windows(n)
        .map(|run| {
            run.iter().fold(1_125_899_906_842_597_i64, |hash, word| {
                hash.wrapping_mul(31).wrapping_add(i64::from(hash_code(word)))
            })
        })
        .collect()
}
