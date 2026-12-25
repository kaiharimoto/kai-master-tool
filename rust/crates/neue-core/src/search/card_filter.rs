//! `core/search/CardFilter.kt`: the quick filter's state, the monster frames and abilities it reads, and the orders a
//! result list is read in.
//!
//! Every set is "any of" within itself and "all of" across fields, except the link arrows and the effect kinds, which a
//! card must have all of; an empty set filters nothing. Kotlin's sets are lists here: only membership is read. The
//! list in force and the rules are borrowed, as Kotlin shares them, so a cleared filter keeps them.

use std::ops::RangeInclusive;

use super::effect_kinds::{self, EffectKind};
use crate::deck::ban_source::BanSource;
use crate::deck::deck_rules::DeckRules;
use crate::kotlin;
use crate::model::card::{Attribute, BanStatus, Card, CardCategory, Format};

search_enum! {
    /// `MonsterFrame`: a monster's card type, as the frame reads.
    pub enum MonsterFrame {
        /// A Normal monster, a Pendulum one too.
        Normal = "NORMAL",
        /// An Effect monster, by its type line.
        Effect = "EFFECT",
        /// A Ritual monster.
        Ritual = "RITUAL",
        /// A Fusion monster.
        Fusion = "FUSION",
        /// A Synchro monster.
        Synchro = "SYNCHRO",
        /// An Xyz monster.
        Xyz = "XYZ",
        /// A Pendulum monster.
        Pendulum = "PENDULUM",
        /// A Link monster.
        Link = "LINK",
    }
}

impl MonsterFrame {
    /// `label`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Effect => "Effect",
            Self::Ritual => "Ritual",
            Self::Fusion => "Fusion",
            Self::Synchro => "Synchro",
            Self::Xyz => "Xyz",
            Self::Pendulum => "Pendulum",
            Self::Link => "Link",
        }
    }

    /// `matches`: a monster whose frame, lowered whole ([`kotlin::lowercase`]), is this one's; an Effect monster by
    /// its type line, ignoring case Java's way.
    #[must_use]
    pub fn matches(self, card: &Card) -> bool {
        if card.category() != CardCategory::Monster {
            return false;
        }
        let frame = kotlin::lowercase(&card.frame_type);
        match self {
            Self::Normal => frame == "normal" || frame == "normal_pendulum",
            Self::Effect => kotlin::contains_ignore_case(&card.type_name, "Effect"),
            Self::Ritual => frame.starts_with("ritual"),
            Self::Fusion => frame.starts_with("fusion"),
            Self::Synchro => frame.starts_with("synchro"),
            Self::Xyz => frame.starts_with("xyz"),
            Self::Pendulum => frame.ends_with("pendulum"),
            Self::Link => frame == "link",
        }
    }
}

search_enum! {
    /// `MonsterAbility`: the abilities printed in a monster's type line.
    pub enum MonsterAbility {
        /// Tuner.
        Tuner = "TUNER",
        /// Flip.
        Flip = "FLIP",
        /// Gemini.
        Gemini = "GEMINI",
        /// Spirit.
        Spirit = "SPIRIT",
        /// Toon.
        Toon = "TOON",
        /// Union.
        Union = "UNION",
    }
}

impl MonsterAbility {
    /// `label`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Tuner => "Tuner",
            Self::Flip => "Flip",
            Self::Gemini => "Gemini",
            Self::Spirit => "Spirit",
            Self::Toon => "Toon",
            Self::Union => "Union",
        }
    }

    /// `matches`: a monster with a word of its type line this label, ignoring case Java's way (`ſpirit` is Spirit).
    #[must_use]
    pub fn matches(self, card: &Card) -> bool {
        card.category() == CardCategory::Monster
            && kotlin::split(&card.type_name, ' ').any(|word| kotlin::equals_ignore_case(word, self.label()))
    }
}

search_enum! {
    /// `CardSort`: the orders a result list can be read in, each in its natural direction.
    pub enum CardSort {
        /// As the search ranked them.
        Relevance = "RELEVANCE",
        /// By name.
        Name = "NAME",
        /// The highest ATK first.
        Atk = "ATK",
        /// The highest DEF first.
        Def = "DEF",
        /// The highest Level, Rank or Link rating first.
        Level = "LEVEL",
        /// The most Genesys points first.
        Points = "POINTS",
        /// The newest release anywhere first.
        Newest = "NEWEST",
    }
}

impl CardSort {
    /// `label`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Relevance => "Best match",
            Self::Name => "Name",
            Self::Atk => "ATK",
            Self::Def => "DEF",
            Self::Level => "Level",
            Self::Points => "Points",
            Self::Newest => "Newest",
        }
    }

    /// `apply`: `cards`, already in relevance order, in this order; stable, so ties keep relevance. `reverse` turns the
    /// sorted list around, ties too.
    #[must_use]
    pub fn apply(self, mut cards: Vec<&Card>, reverse: bool) -> Vec<&Card> {
        match self {
            Self::Relevance => {}
            Self::Name => cards.sort_by(|a, b| kotlin::compare(&a.name, &b.name)),
            Self::Atk => by_number(&mut cards, |card| card.atk),
            Self::Def => by_number(&mut cards, |card| card.def),
            Self::Level => by_number(&mut cards, |card| card.level.or(card.link_value)),
            Self::Points => by_number(&mut cards, |card| card.genesys_points),
            Self::Newest => {
                let mut keyed: Vec<(String, &Card)> =
                    cards.iter().map(|card| (CardFilter::newest(card), *card)).collect();
                keyed.sort_by(|(a, _), (b, _)| kotlin::compare(b, a));
                cards = keyed.into_iter().map(|(_, card)| card).collect();
            }
        }
        if reverse {
            cards.reverse();
        }
        cards
    }
}

/// `sortedByDescending { number ?: -1 }`: the largest first, a missing number as -1, ties as they were.
fn by_number(cards: &mut [&Card], number: fn(&Card) -> Option<i32>) {
    cards.sort_by_key(|card| std::cmp::Reverse(number(card).unwrap_or(-1)));
}

/// `CardProperties.SPELL`: a Spell's properties, as YGOPRODeck spells them.
pub const SPELL_PROPERTIES: [&str; 6] = ["Normal", "Continuous", "Quick-Play", "Equip", "Field", "Ritual"];

/// `CardProperties.TRAP`: a Trap's properties.
pub const TRAP_PROPERTIES: [&str; 3] = ["Normal", "Continuous", "Counter"];

/// `CardProperties.ALL`: both, each once, the Spell's order first.
pub const ALL_PROPERTIES: [&str; 7] = ["Normal", "Continuous", "Quick-Play", "Equip", "Field", "Ritual", "Counter"];

/// `LINK_ARROWS`: the link arrows as YGOPRODeck spells them, in reading order round the card.
pub const LINK_ARROWS: [&str; 8] =
    ["Top-Left", "Top", "Top-Right", "Left", "Right", "Bottom-Left", "Bottom", "Bottom-Right"];

/// `CardFilter`: the quick filter's state. Kotlin's `IntRange` is a [`RangeInclusive`].
#[derive(Clone)]
pub struct CardFilter<'a> {
    /// Card categories, any of.
    pub categories: Vec<CardCategory>,
    /// Attributes, any of.
    pub attributes: Vec<Attribute>,
    /// Monster types, read with [`CardFilter::properties`] as one choice.
    pub races: Vec<String>,
    /// Levels, any of.
    pub levels: Vec<i32>,
    /// Archetypes, any of.
    pub archetypes: Vec<String>,
    /// Statuses on the list in force, any of.
    pub ban_statuses: Vec<BanStatus>,
    /// ATK, at least and at most; a card with none is never inside.
    pub atk_range: Option<RangeInclusive<i32>>,
    /// DEF, at least and at most; a card with none is never inside.
    pub def_range: Option<RangeInclusive<i32>>,
    /// Only Extra Deck cards, only main-deck ones, or none for both.
    pub extra_deck_only: Option<bool>,
    /// The region whose list and dates are read.
    pub format: Format,
    /// Monster frames, any of.
    pub frames: Vec<MonsterFrame>,
    /// Monster abilities, any of.
    pub abilities: Vec<MonsterAbility>,
    /// A Spell's or Trap's property, read with [`CardFilter::races`]: a monster of one of those, or a Spell or Trap of
    /// one of these.
    pub properties: Vec<String>,
    /// Link ratings, any of.
    pub link_ratings: Vec<i32>,
    /// Pendulum scales, any of.
    pub scales: Vec<i32>,
    /// Link arrows the card must point all of.
    pub link_arrows: Vec<String>,
    /// What the card must do, all of.
    pub effects: Vec<EffectKind>,
    /// The order results are listed in: never hides a card.
    pub sort: CardSort,
    /// Turns [`CardFilter::sort`] around.
    pub reverse: bool,
    /// Only these passcodes: a list of cards kept for consideration, never a facet.
    pub only_ids: Option<Vec<i32>>,
    /// The list [`CardFilter::ban_statuses`] reads; none is the pool's own status in [`CardFilter::format`].
    pub ban_source: Option<&'a dyn BanSource>,
    /// The rules in force, for [`CardFilter::legal_only`].
    pub rules: Option<&'a DeckRules>,
    /// The day the rules are read on when they name none, `yyyy-MM-dd`.
    pub today: String,
    /// Only cards the rules let into a deck.
    pub legal_only: bool,
    /// Genesys points, at least and at most; a card with none listed is never inside.
    pub points: Option<RangeInclusive<i32>>,
    /// Released in the region on or after this day.
    pub released_after: Option<String>,
    /// Out in the OCG and not yet in the TCG.
    pub not_yet_in_tcg: bool,
    /// The order [`CardFilter::only_ids`] came in, best first, read in the name's place when no query ranks.
    pub ranked: Option<Vec<i32>>,
}

impl Default for CardFilter<'_> {
    fn default() -> Self {
        CardFilter::NONE
    }
}

/// Whether `value` is inside `range`, a missing value never.
fn inside(range: Option<&RangeInclusive<i32>>, value: Option<i32>) -> bool {
    range.is_none_or(|range| value.is_some_and(|value| range.contains(&value)))
}

impl CardFilter<'static> {
    /// `CardFilter.NONE`: no facet, the TCG, relevance.
    pub const NONE: Self = CardFilter {
        categories: Vec::new(),
        attributes: Vec::new(),
        races: Vec::new(),
        levels: Vec::new(),
        archetypes: Vec::new(),
        ban_statuses: Vec::new(),
        atk_range: None,
        def_range: None,
        extra_deck_only: None,
        format: Format::Tcg,
        frames: Vec::new(),
        abilities: Vec::new(),
        properties: Vec::new(),
        link_ratings: Vec::new(),
        scales: Vec::new(),
        link_arrows: Vec::new(),
        effects: Vec::new(),
        sort: CardSort::Relevance,
        reverse: false,
        only_ids: None,
        ban_source: None,
        rules: None,
        today: String::new(),
        legal_only: false,
        points: None,
        released_after: None,
        not_yet_in_tcg: false,
        ranked: None,
    };
}

impl CardFilter<'static> {
    /// `CardFilter.ofType(card, format)`: every card of `card`'s own type: a monster's race, or a Spell's or Trap's property.
    #[must_use]
    pub fn of_type(card: &Card, format: Format) -> Self {
        let own: Vec<String> = card.race.iter().cloned().collect();
        let monster = card.category() == CardCategory::Monster;
        let (races, properties) = if monster { (own, Vec::new()) } else { (Vec::new(), own) };
        CardFilter { races, format, properties, ..CardFilter::NONE }
    }
}

impl<'a> CardFilter<'a> {
    /// `activeFacetCount`: the facets in use, for the "Filters (3)" badge. The order, the list and the rules are none.
    #[must_use]
    pub fn active_facet_count(&self) -> usize {
        [
            !self.categories.is_empty(),
            !self.attributes.is_empty(),
            !self.races.is_empty(),
            !self.levels.is_empty(),
            !self.archetypes.is_empty(),
            !self.ban_statuses.is_empty(),
            self.atk_range.is_some(),
            self.def_range.is_some(),
            self.extra_deck_only.is_some(),
            !self.frames.is_empty(),
            !self.abilities.is_empty(),
            !self.properties.is_empty(),
            !self.link_ratings.is_empty(),
            !self.scales.is_empty(),
            !self.link_arrows.is_empty(),
            !self.effects.is_empty(),
            self.legal_only,
            self.points.is_some(),
            self.released_after.is_some(),
            self.not_yet_in_tcg,
        ]
        .iter()
        .filter(|on| **on)
        .count()
    }

    /// `isActive`: some facet in use.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active_facet_count() > 0
    }

    /// `matches`: whether `card` passes every facet in use.
    #[must_use]
    pub fn matches(&self, card: &Card) -> bool {
        let race_in = |set: &[String]| card.race.as_ref().is_some_and(|race| set.contains(race));
        if !self.categories.is_empty() && !self.categories.contains(&card.category()) {
            return false;
        }
        if !self.attributes.is_empty() && !self.attributes.contains(&card.attribute) {
            return false;
        }
        if self.only_ids.as_ref().is_some_and(|ids| !ids.contains(&card.id.0)) {
            return false;
        }
        if !self.races.is_empty() || !self.properties.is_empty() {
            let monster = !self.races.is_empty() && card.category() == CardCategory::Monster && race_in(&self.races);
            let spell_trap =
                !self.properties.is_empty() && card.category() != CardCategory::Monster && race_in(&self.properties);
            if !monster && !spell_trap {
                return false;
            }
        }
        if !self.frames.is_empty() && !self.frames.iter().any(|frame| frame.matches(card)) {
            return false;
        }
        if !self.abilities.is_empty() && !self.abilities.iter().any(|ability| ability.matches(card)) {
            return false;
        }
        let any_of =
            |set: &[i32], value: Option<i32>| set.is_empty() || value.is_some_and(|value| set.contains(&value));
        if !any_of(&self.link_ratings, card.link_value) || !any_of(&self.scales, card.pendulum_scale) {
            return false;
        }
        if !self.link_arrows.iter().all(|arrow| card.link_markers.contains(arrow)) {
            return false;
        }
        if !any_of(&self.levels, card.level) {
            return false;
        }
        if !self.archetypes.is_empty() && !card.archetype.as_ref().is_some_and(|a| self.archetypes.contains(a)) {
            return false;
        }
        if !self.ban_statuses.is_empty() {
            let status = self.ban_source.map_or_else(|| card.ban_status(self.format), |list| list.status_of(card));
            if !self.ban_statuses.contains(&status) {
                return false;
            }
        }
        if self.extra_deck_only.is_some_and(|extra| card.is_extra_deck() != extra) {
            return false;
        }
        // A monster with no ATK or DEF (a Link has no DEF), or a card with no points listed, is never inside a range.
        if !inside(self.atk_range.as_ref(), card.atk)
            || !inside(self.def_range.as_ref(), card.def)
            || !inside(self.points.as_ref(), card.genesys_points)
        {
            return false;
        }
        if self.not_yet_in_tcg {
            let coming = card.ocg_date.is_some()
                && card.tcg_date.as_deref().is_none_or(|tcg| {
                    !self.today.is_empty() && kotlin::compare(tcg, &self.today) == std::cmp::Ordering::Greater
                });
            if !coming {
                return false;
            }
        }
        if let Some(day) = &self.released_after {
            let Some(date) = self.release_date(card) else { return false };
            if kotlin::compare(date, day) == std::cmp::Ordering::Less {
                return false;
            }
        }
        if self.legal_only {
            let own;
            let rules = if let Some(rules) = self.rules {
                rules
            } else {
                own = DeckRules { format: self.format, ..DeckRules::default() };
                &own
            };
            let today = if self.today.is_empty() { "9999-12-31" } else { self.today.as_str() };
            if rules.standing(card, today).blocked {
                return false;
            }
        }
        // Last, because it reads the card's text.
        self.effects.is_empty() || effect_kinds::has_all(card, &self.effects)
    }

    /// `cleared`: every facet cleared, the format, the order, the list, the rules and the day kept.
    #[must_use]
    pub fn cleared(&self) -> CardFilter<'a> {
        CardFilter {
            format: self.format,
            sort: self.sort,
            reverse: self.reverse,
            only_ids: self.only_ids.clone(),
            ban_source: self.ban_source,
            rules: self.rules,
            today: self.today.clone(),
            ranked: self.ranked.clone(),
            ..CardFilter::NONE
        }
    }

    /// `releaseDate`: the card's release in the region searched, the TCG's under Genesys; none when not known.
    #[must_use]
    pub fn release_date<'c>(&self, card: &'c Card) -> Option<&'c str> {
        let genesys = self.rules.is_some_and(|rules| rules.genesys_cap.is_some());
        if self.format == Format::Ocg && !genesys { card.ocg_date.as_deref() } else { card.tcg_date.as_deref() }
    }

    /// `CardFilter.newest`: the newest day the card was released anywhere, for [`CardSort::Newest`]; empty when none.
    #[must_use]
    pub fn newest(card: &Card) -> String {
        let mut newest: Option<&str> = None;
        for date in card.tcg_date.iter().chain(&card.ocg_date) {
            if newest.is_none_or(|best| kotlin::compare(best, date) == std::cmp::Ordering::Less) {
                newest = Some(date);
            }
        }
        newest.unwrap_or_default().to_string()
    }
}
