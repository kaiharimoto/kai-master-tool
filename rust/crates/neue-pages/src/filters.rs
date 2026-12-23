//! Every way to narrow the pool (`Filters.kt`'s `FilterPanel`), a facet a row: the pool's own under its search, and the search
//! pop-out's, always open. It keeps nothing of the search: a press says the filter that comes of it. What is being typed in
//! it is its [`Filling`]'s.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use neue_core::deck::deck_rules::DeckRules;
use neue_core::input::touch_metrics::CHIP_GAP;
use neue_core::kotlin;
use neue_core::model::card::{Attribute, BanStatus, CardCategory};
use neue_core::search::card_filter::{ALL_PROPERTIES, CardFilter, CardSort, LINK_ARROWS, MonsterAbility, MonsterFrame};
use neue_core::search::card_index::CardIndex;
use neue_core::search::effect_kinds::EffectKind;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use crate::desk::Input;
use crate::inspector::attribute_words;
use crate::parts::{self, Writing, Wrote};

/// The most ATK, DEF or points a range left open reaches (`MAX_STAT`).
const MOST: i32 = 99_999;
/// How many archetypes what is typed offers.
const OFFERED: usize = 12;

const ATTRIBUTES: [Attribute; 7] = [
    Attribute::Dark,
    Attribute::Light,
    Attribute::Earth,
    Attribute::Water,
    Attribute::Fire,
    Attribute::Wind,
    Attribute::Divine,
];
const CATEGORIES: [(CardCategory, &str); 3] =
    [(CardCategory::Monster, "Monster"), (CardCategory::Spell, "Spell"), (CardCategory::Trap, "Trap")];
const STATUSES: [(BanStatus, &str); 4] = [
    (BanStatus::Forbidden, "Forbidden"),
    (BanStatus::Limited, "Limited"),
    (BanStatus::SemiLimited, "Semi-limited"),
    (BanStatus::Unlimited, "Unlimited"),
];
const GLYPHS: [&str; 8] =
    ["\u{2196}", "\u{2191}", "\u{2197}", "\u{2190}", "\u{2192}", "\u{2199}", "\u{2193}", "\u{2198}"];
const MONTHS: [(i32, &str); 2] = [(3, "Last 3 months"), (12, "Last year")];

/// `item` put in `set`, or taken out of it.
fn turn<T: PartialEq>(set: &mut Vec<T>, item: T) {
    match set.iter().position(|kept| *kept == item) {
        Some(at) => drop(set.remove(at)),
        None => set.push(item),
    }
}

/// `today` less `months`, the day kept, at most the 28th (`monthsBefore`).
fn months_before(today: &str, months: i32) -> Option<String> {
    let part = |at: std::ops::Range<usize>| today.get(at).and_then(|words| words.parse::<i32>().ok());
    let (year, month, day) = (part(0..4)?, part(5..7)?, part(8..10)?);
    let total = year * 12 + (month - 1) - months;
    Some(format!("{:04}-{:02}-{:02}", total / 12, total % 12 + 1, day.min(28)))
}

/// What is typed in the panel's fields as it is typed, which of them has the keys, and the pool's monster types.
#[derive(Default)]
pub struct Filling {
    /// Each field's words, by its name.
    said: BTreeMap<String, String>,
    writing: Option<Writing>,
    /// Every type a monster of the pool has, by where the pool's cards are.
    races: RefCell<Option<(usize, Vec<String>)>>,
    /// The facet open in the pool's index, and whether those asked of least are shown there.
    open: Option<Facet>,
    more: bool,
}

/// A way to narrow the pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Facet {
    Order,
    Rules,
    Points,
    Card,
    Frame,
    Ability,
    Attribute,
    Race,
    Property,
    Level,
    Link,
    Scale,
    Arrows,
    Atk,
    Def,
    Effect,
    Archetype,
    Banlist,
}

impl Facet {
    /// Every one, in Kotlin's order.
    const ALL: [Facet; 18] = [
        Facet::Order,
        Facet::Rules,
        Facet::Points,
        Facet::Card,
        Facet::Frame,
        Facet::Ability,
        Facet::Attribute,
        Facet::Race,
        Facet::Property,
        Facet::Level,
        Facet::Link,
        Facet::Scale,
        Facet::Arrows,
        Facet::Atk,
        Facet::Def,
        Facet::Effect,
        Facet::Archetype,
        Facet::Banlist,
    ];

    /// The index's order, what a card is standing open over it: what is printed at a card's head first, then its text, then
    /// what is not on the card.
    const INDEX: [Facet; 17] = [
        Facet::Frame,
        Facet::Attribute,
        Facet::Level,
        Facet::Race,
        Facet::Link,
        Facet::Atk,
        Facet::Def,
        Facet::Property,
        Facet::Effect,
        Facet::Archetype,
        Facet::Rules,
        Facet::Points,
        Facet::Banlist,
        Facet::Ability,
        Facet::Scale,
        Facet::Arrows,
        Facet::Order,
    ];

    /// Whether it is in the index without More.
    fn often(self) -> bool {
        matches!(
            self,
            Facet::Frame
                | Facet::Attribute
                | Facet::Race
                | Facet::Level
                | Facet::Atk
                | Facet::Effect
                | Facet::Archetype
                | Facet::Rules
                | Facet::Points
                | Facet::Order
        )
    }

    /// What the open panel calls it, as Kotlin's does.
    fn label(self) -> &'static str {
        match self {
            Facet::Order => "Order",
            Facet::Rules => "The rules in force",
            Facet::Points => "Genesys points",
            Facet::Card => "Card",
            Facet::Frame => "Monster type",
            Facet::Ability => "Ability",
            Facet::Attribute => "Attribute",
            Facet::Race => "Type",
            Facet::Property => "Spell and trap property",
            Facet::Level => "Level or rank",
            Facet::Link => "Link rating",
            Facet::Scale => "Pendulum scale",
            Facet::Arrows => "Link arrows \u{b7} every one chosen",
            Facet::Atk => "ATK",
            Facet::Def => "DEF",
            Facet::Effect => "Effect \u{b7} every one chosen",
            Facet::Archetype => "Archetype",
            Facet::Banlist => "Banlist",
        }
    }

    /// Whether what it offers is words to press, and not fields or arrows.
    fn of_words(self) -> bool {
        !matches!(self, Facet::Points | Facet::Atk | Facet::Def | Facet::Arrows | Facet::Archetype)
    }

    /// What it says while the filter asks nothing of it.
    fn nothing(self) -> &'static str {
        if self == Facet::Order { CardSort::ENTRIES[0].label() } else { "Any" }
    }

    /// What the index calls it: a name that fits its column, and no two alike. "Monster type" and "Type" were taken for each
    /// other (`docs/usability/first-deck.md`).
    fn name(self) -> &'static str {
        match self {
            Facet::Frame => "Kind of monster",
            Facet::Rules => "Legal and new",
            Facet::Property => "Spell or trap",
            Facet::Arrows => "Link arrows",
            Facet::Effect => "Effect",
            other => other.label(),
        }
    }
}

/// What a level says while it finds ranks as well.
const RANKS: &str = "Ranks too. \u{201c}Main deck\u{201d} leaves them out.";

/// The room between an open line and what it offers, in dp.
pub(crate) const ABOVE: f32 = 2.0;

/// What the index's open facet offers, after the prefix: its box, to know how tall it is.
pub(crate) const UNDER: &str = "under";

/// The panel as it is drawn: for whom, and what it reads.
pub(crate) struct Panel<'a> {
    pub kit: &'a Kit,
    pub index: &'a CardIndex,
    pub filter: &'a CardFilter<'static>,
    pub rules: &'a DeckRules,
    pub today: &'a str,
    pub filling: &'a Filling,
    /// What the names of its presses begin with.
    pub prefix: &'a str,
}

impl Filling {
    /// The field that has the keys says this; none while none has them.
    pub(crate) fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }

    /// The keys taken from it.
    pub(crate) fn let_go(&mut self) {
        self.writing = None;
    }

    /// Whether what it says is out of step with a filter cleared from elsewhere: a range that is none clears its fields.
    pub(crate) fn follow(&mut self, filter: &CardFilter<'_>) {
        for (part, range) in ranges(filter) {
            if range.is_none() {
                self.said.retain(|name, _| !name.starts_with(part));
                self.writing.take_if(|w| w.name.starts_with(part) && !w.field.text().is_empty());
            }
        }
    }

    fn races(&self, index: &CardIndex) -> Vec<String> {
        let at = index.cards().as_ptr().addr();
        let mut kept = self.races.borrow_mut();
        if kept.as_ref().is_none_or(|(of, _)| *of != at) {
            let monsters = index.cards().iter().filter(|card| card.category() == CardCategory::Monster);
            let mut races: Vec<String> =
                monsters.filter_map(|card| card.race.clone()).filter(|race| !kotlin::is_blank(race)).collect();
            races.sort_by(|a, b| kotlin::compare(a, b));
            races.dedup();
            *kept = Some((at, races));
        }
        kept.as_ref().map(|(_, races)| races.clone()).unwrap_or_default()
    }

    /// Whether a facet has a line in the index before More is asked for.
    fn at_once(facet: Facet, filter: &CardFilter<'_>) -> bool {
        let of = &filter.categories;
        facet.often() || (facet == Facet::Property && !of.is_empty() && !of.contains(&CardCategory::Monster))
    }

    /// The line `name` pressed folds the one open, when there is another: what that one is called after the prefix, and
    /// whether it goes with what it offered, being seldom asked and asking nothing.
    pub(crate) fn folds(&self, filter: &CardFilter<'_>, name: &str) -> Option<(String, bool)> {
        let open = self.open.filter(|open| name.starts_with("row:") && name.get(4..) != Some(open.name()))?;
        let goes = !(self.more || Self::at_once(open, filter) || asks(filter, open, "").is_some());
        Some((format!("row:{}", open.name()), goes))
    }

    fn says(&self, name: &str) -> &str {
        self.said.get(name).map_or("", String::as_str)
    }

    /// Something of the panel pressed, by its name after the prefix: the filter that comes of it, when it makes another.
    pub(crate) fn chose(
        &mut self,
        filter: &CardFilter<'static>,
        today: &str,
        name: &str,
    ) -> Option<CardFilter<'static>> {
        let (part, which) = name.split_once(':').unwrap_or((name, ""));
        if let Some(end) = ["low", "high"].into_iter().find(|end| *end == which) {
            let said = shown(filter, part, end, self);
            self.writing = Some(Writing::new(name, &said, false));
            return None;
        }
        if name == "archetype" {
            self.writing = Some(Writing::new(name, self.says(name), false));
            return None;
        }
        self.writing = None;
        if name == "more" {
            self.more = !self.more;
            return None;
        }
        if part == "row" {
            let facet = Facet::INDEX.into_iter().find(|facet| facet.name() == which);
            self.open = facet.filter(|_| self.open != facet);
            // There is one thing to do at an archetype, and it begins with typing.
            if self.open == Some(Facet::Archetype) {
                self.writing = Some(Writing::new("archetype", self.says("archetype"), false));
            }
            return None;
        }
        let mut f = filter.clone();
        let at = which.parse::<usize>().unwrap_or(usize::MAX);
        match part {
            "order" => f.sort = *CardSort::ENTRIES.get(at)?,
            "reverse" => f.reverse = !f.reverse,
            "legal" => f.legal_only = !f.legal_only,
            "coming" => f.not_yet_in_tcg = !f.not_yet_in_tcg,
            "since" => {
                let day = months_before(today, MONTHS.get(at)?.0)?;
                f.released_after = Some(day).filter(|day| f.released_after.as_ref() != Some(day));
            }
            "card" => turn(&mut f.categories, CATEGORIES.get(at)?.0),
            "main" | "extra" => {
                let extra = Some(part == "extra");
                f.extra_deck_only = extra.filter(|_| f.extra_deck_only != extra);
            }
            "frame" => turn(&mut f.frames, *MonsterFrame::ENTRIES.get(at)?),
            "ability" => turn(&mut f.abilities, *MonsterAbility::ENTRIES.get(at)?),
            "attribute" => turn(&mut f.attributes, *ATTRIBUTES.get(at)?),
            "race" => turn(&mut f.races, which.to_string()),
            "property" => turn(&mut f.properties, (*ALL_PROPERTIES.get(at)?).to_string()),
            "level" => turn(&mut f.levels, which.parse().ok()?),
            "link" => turn(&mut f.link_ratings, which.parse().ok()?),
            "scale" => turn(&mut f.scales, which.parse().ok()?),
            "arrow" => turn(&mut f.link_arrows, (*LINK_ARROWS.get(at)?).to_string()),
            "effect" => turn(&mut f.effects, *EffectKind::ENTRIES.get(at)?),
            "archetype" => turn(&mut f.archetypes, which.to_string()),
            "ban" => turn(&mut f.ban_statuses, STATUSES.get(at)?.0),
            "clear" => f = f.cleared(),
            _ => return None,
        }
        self.follow(&f);
        Some(f)
    }

    /// An input while one of its fields has the keys: whether it was the field's, and the filter that comes of it.
    pub(crate) fn takes(
        &mut self,
        filter: &CardFilter<'static>,
        input: &Input<'_>,
    ) -> (bool, Option<CardFilter<'static>>) {
        let Some(writing) = &mut self.writing else { return (false, None) };
        match writing.takes(input) {
            Wrote::Nothing => (false, None),
            Wrote::Moved => (true, None),
            Wrote::Done => {
                self.writing = None;
                (true, None)
            }
            Wrote::Changed => {
                let name = writing.name.clone();
                let Some(part) = name.split_once(':').map(|(part, _)| part.to_string()) else {
                    self.said.insert(name, writing.field.text().to_string());
                    return (true, None);
                };
                // Five figures and nothing else.
                writing.kept(writing.field.text().chars().filter(char::is_ascii_digit).take(5).collect());
                let words = writing.field.text().to_string();
                let other = if name.ends_with("low") { "high" } else { "low" };
                let beside = shown(filter, &part, other, self);
                self.said.insert(name, words);
                self.said.insert(format!("{part}:{other}"), beside);
                let bound = |end: &str| self.says(&format!("{part}:{end}")).parse::<i32>().ok();
                let range = match (bound("low"), bound("high")) {
                    (None, None) => None,
                    (low, high) => Some(low.unwrap_or(0)..=high.unwrap_or(MOST)),
                };
                let mut f = filter.clone();
                match part.as_str() {
                    "atk" => f.atk_range = range,
                    "def" => f.def_range = range,
                    _ => f.points = range,
                }
                (true, Some(f))
            }
        }
    }
}

/// The panel's three ranges, by the names of their fields.
fn ranges<'f>(filter: &'f CardFilter<'_>) -> [(&'static str, Option<&'f RangeInclusive<i32>>); 3] {
    [("atk", filter.atk_range.as_ref()), ("def", filter.def_range.as_ref()), ("points", filter.points.as_ref())]
}

/// What the `end` of the range `part` says: as it was typed, else as the filter has it, an end left open as nothing.
fn shown(filter: &CardFilter<'_>, part: &str, end: &str, filling: &Filling) -> String {
    if let Some(said) = filling.said.get(&format!("{part}:{end}")) {
        return said.clone();
    }
    let range = ranges(filter).into_iter().find(|(name, _)| *name == part).and_then(|(_, range)| range);
    let bound = match (range, end) {
        (Some(range), "low") => Some(*range.start()).filter(|low| *low > 0),
        (Some(range), _) => Some(*range.end()).filter(|high| *high < MOST),
        (None, _) => None,
    };
    bound.map(|bound| bound.to_string()).unwrap_or_default()
}

impl Panel<'_> {
    fn gap(&self) -> i32 {
        self.kit.px(if self.kit.touch { CHIP_GAP as f32 } else { 4.0 })
    }

    /// A facet's values, wrapping.
    fn chips(&self, chips: Vec<Node>) -> Node {
        Node::flow(self.gap(), Along::Start, self.gap(), chips)
    }

    /// One value of a facet: a size down on the desk, since a row holds a dozen.
    fn chip(&self, name: impl std::fmt::Display, label: &str, on: bool) -> Node {
        let press = Press::new(format!("{}{name}", self.prefix)).caption(if on { "Clear" } else { "Filter" });
        let tag = self.kit.tag(label, on, None);
        let tag = if self.kit.touch { tag } else { tag.outside(vec![Modifier::Height(self.kit.px(24.0))]) };
        tag.pressing(press)
    }

    fn field(&self, name: &str, width: f32, placeholder: &str, says: &str) -> Node {
        let (said, caret) = parts::written(self.filling.writing.as_ref(), name, says);
        let field = self.kit.dense_typed(said, placeholder, caret).with(Modifier::FillMaxWidth);
        // A finger's is a finger tall, its words in the middle of it.
        Node::stack((Bias::START, Bias::CENTER), vec![field]).outside(vec![
            Modifier::Width(self.kit.px(width)),
            Modifier::HeightIn(if self.kit.touch { self.kit.line() } else { 0 }, INFINITY),
            Modifier::Press(Press::field(format!("{}{name}", self.prefix))),
        ])
    }

    /// Between two numbers, either left blank for no bound.
    fn range(&self, part: &str) -> Node {
        let end = |end: &str, placeholder: &str| {
            let name = format!("{part}:{end}");
            self.field(&name, 72.0, placeholder, &shown(self.filter, part, end, self.filling))
        };
        let ends = vec![end("low", "From"), self.kit.words("\u{2013}", false, true), end("high", "To")];
        Node::row(self.kit.px(8.0), Bias::CENTER, ends)
    }

    /// The link arrows as they stand round a Link card, every one chosen required.
    fn arrows(&self) -> Node {
        let size = if self.kit.touch { self.kit.line() } else { self.kit.px(26.0) };
        let gap = self.kit.px(2.0);
        let square = |at: usize| {
            let on = self.filter.link_arrows.iter().any(|arrow| arrow == LINK_ARROWS[at]);
            let press = Press::labelled(format!("{}arrow:{at}", self.prefix), LINK_ARROWS[at]).caption(if on {
                "Clear"
            } else {
                "Filter"
            });
            let square = Node::stack((Bias::CENTER, Bias::CENTER), vec![self.kit.words(GLYPHS[at], on, !on)]);
            square.outside(vec![Modifier::Width(size), Modifier::Height(size)]).pressing(press)
        };
        let middle = Node::space().with(Modifier::Width(size)).with(Modifier::Height(size));
        let rows = vec![
            Node::row(gap, Bias::START, vec![square(0), square(1), square(2)]),
            Node::row(gap, Bias::START, vec![square(3), middle, square(4)]),
            Node::row(gap, Bias::START, vec![square(5), square(6), square(7)]),
        ];
        Node::column(gap, Bias::START, rows)
    }

    /// Archetypes found by typing: those chosen, and up to a dozen that hold what is typed, those that begin with it first.
    fn archetypes(&self) -> Node {
        let chosen = &self.filter.archetypes;
        let typed = self.filling.says("archetype");
        let wanted = kotlin::trim(typed);
        let mut offered = Vec::new();
        if !wanted.is_empty() {
            let holds = |a: &String| kotlin::contains_ignore_case(a, wanted);
            offered = self.index.archetypes().into_iter().filter(holds).collect();
            let small = wanted.to_lowercase();
            offered.sort_by_key(|a| !a.to_lowercase().starts_with(&small));
            offered.truncate(OFFERED);
        }
        let mut kept = chosen.clone();
        kept.sort_by(|a, b| kotlin::compare(a, b));
        let chip = |a: &String, on: bool| self.chip(format_args!("archetype:{a}"), a, on);
        let chips: Vec<Node> = kept
            .iter()
            .map(|a| chip(a, true))
            .chain(offered.iter().filter(|a| !chosen.contains(a)).map(|a| chip(a, false)))
            .collect();
        let field = self.field("archetype", 220.0, "Type an archetype", typed);
        Node::column(self.kit.px(6.0), Bias::START, vec![field, self.chips(chips)])
    }

    /// Whether a facet could narrow anything: with Spell chosen the monsters' could not, and points are asked where they are
    /// counted, or where the filter already asks of them.
    fn applies(&self, facet: Facet) -> bool {
        let f = self.filter;
        let has = |category| f.categories.is_empty() || f.categories.contains(&category);
        match facet {
            Facet::Points => self.rules.genesys_cap.is_some() || f.points.is_some(),
            Facet::Property => has(CardCategory::Spell) || has(CardCategory::Trap),
            Facet::Frame
            | Facet::Ability
            | Facet::Attribute
            | Facet::Race
            | Facet::Level
            | Facet::Link
            | Facet::Scale
            | Facet::Arrows
            | Facet::Atk
            | Facet::Def => has(CardCategory::Monster),
            Facet::Order | Facet::Rules | Facet::Card | Facet::Effect | Facet::Archetype | Facet::Banlist => true,
        }
    }

    /// What a facet offers.
    fn offers(&self, facet: Facet) -> Node {
        let f = self.filter;
        let numbers = |part: &str, of: RangeInclusive<i32>, chosen: &[i32]| -> Vec<Node> {
            of.map(|n| self.chip(format_args!("{part}:{n}"), &n.to_string(), chosen.contains(&n))).collect()
        };
        self.chips(match facet {
            Facet::Order => {
                let sorts = CardSort::ENTRIES.iter().enumerate();
                let mut order: Vec<Node> = sorts
                    .map(|(i, sort)| self.chip(format_args!("order:{i}"), sort.label(), f.sort == *sort))
                    .collect();
                order.push(self.chip("reverse", if f.reverse { "\u{2191} Reversed" } else { "\u{2193}" }, f.reverse));
                order
            }
            Facet::Rules => {
                let mut rules = vec![
                    self.chip("legal", "Legal only", f.legal_only),
                    self.chip("coming", "Not yet in the TCG", f.not_yet_in_tcg),
                ];
                for (i, (months, label)) in MONTHS.iter().enumerate() {
                    if let Some(day) = months_before(self.today, *months) {
                        rules.push(self.chip(format_args!("since:{i}"), label, f.released_after == Some(day)));
                    }
                }
                rules
            }
            Facet::Card => {
                let values = CATEGORIES.iter().enumerate();
                let mut cards: Vec<Node> = values
                    .map(|(i, (value, label))| self.chip(format_args!("card:{i}"), label, f.categories.contains(value)))
                    .collect();
                cards.push(self.chip("main", "Main deck", f.extra_deck_only == Some(false)));
                cards.push(self.chip("extra", "Extra deck", f.extra_deck_only == Some(true)));
                cards
            }
            Facet::Frame => {
                let values = MonsterFrame::ENTRIES.iter().enumerate();
                values.map(|(i, v)| self.chip(format_args!("frame:{i}"), v.label(), f.frames.contains(v))).collect()
            }
            Facet::Ability => {
                let values = MonsterAbility::ENTRIES.iter().enumerate();
                let chip = |(i, v): (usize, &MonsterAbility)| {
                    self.chip(format_args!("ability:{i}"), v.label(), f.abilities.contains(v))
                };
                values.map(chip).collect()
            }
            Facet::Attribute => {
                let values = ATTRIBUTES.iter().enumerate();
                let chip = |(i, v): (usize, &Attribute)| {
                    self.chip(format_args!("attribute:{i}"), attribute_words(*v), f.attributes.contains(v))
                };
                values.map(chip).collect()
            }
            Facet::Race => {
                let races = self.filling.races(self.index);
                races.iter().map(|race| self.chip(format_args!("race:{race}"), race, f.races.contains(race))).collect()
            }
            Facet::Property => {
                let on = |p: &str| f.properties.iter().any(|kept| kept == p);
                let values = ALL_PROPERTIES.iter().enumerate();
                values.map(|(i, p)| self.chip(format_args!("property:{i}"), p, on(p))).collect()
            }
            Facet::Level => numbers("level", 0..=13, &f.levels),
            Facet::Link => numbers("link", 1..=6, &f.link_ratings),
            Facet::Scale => numbers("scale", 0..=13, &f.scales),
            Facet::Effect => {
                let values = EffectKind::ENTRIES.iter().enumerate();
                values.map(|(i, v)| self.chip(format_args!("effect:{i}"), v.label(), f.effects.contains(v))).collect()
            }
            Facet::Banlist => {
                let values = STATUSES.iter().enumerate();
                let chip = |(i, (v, label)): (usize, &(BanStatus, &str))| {
                    self.chip(format_args!("ban:{i}"), label, f.ban_statuses.contains(v))
                };
                values.map(chip).collect()
            }
            Facet::Points => return self.range("points"),
            Facet::Atk => return self.range("atk"),
            Facet::Def => return self.range("def"),
            Facet::Arrows => return self.arrows(),
            Facet::Archetype => return self.archetypes(),
        })
    }

    /// What clears the filters on, and says how many they are.
    fn clears(&self) -> Option<Node> {
        let active = self.filter.active_facet_count();
        let words = format!("Clear {active} filter{}", if active == 1 { "" } else { "s" });
        let clear = || self.kit.action(&words, ActionStyle::default());
        let press = || Press::new(format!("{}clear", self.prefix));
        (active > 0).then(|| clear().pressing(press()).outside(vec![self.kit.flush_start()]))
    }

    /// The whole of it, every facet open: facets that cannot apply are not there.
    pub(crate) fn draw(&self) -> Node {
        let facets = Facet::ALL.into_iter().filter(|facet| self.applies(*facet)).map(|facet| {
            let label = match facet {
                Facet::Rules => format!("The rules in force \u{b7} {}", self.rules.short(None)),
                _ => facet.label().to_string(),
            };
            Node::column(self.kit.px(6.0), Bias::START, vec![self.kit.label(&label, true), self.offers(facet)])
        });
        Node::column(self.kit.px(14.0), Bias::START, facets.chain(self.clears()).collect())
    }

    /// The same as an index: a line a facet, what it asks now beside its name, and a press opens what it offers under it, one
    /// at a time. What a card is stands open, being five words. The facets asked of least are behind More, unless one is in
    /// use. Kotlin's pool has every facet open, in a box that shows four of them (`docs/improve/filters.md`).
    pub(crate) fn index(&self) -> Node {
        // One that asks anything keeps its line whether it applies or not: a level asked of Spells finds nothing, and the
        // line is what says why.
        let shown = |facet: &Facet| {
            let at_once = Filling::at_once(*facet, self.filter) || self.filling.more;
            let applies = self.applies(*facet) && (at_once || self.filling.open == Some(*facet));
            applies || self.asks(*facet).is_some()
        };
        let kit = self.kit;
        let under = |facet: Facet, above: f32, below: f32| {
            let node = self.offers(facet).with(Modifier::Padding(0, kit.px(above), 0, kit.px(below)));
            let node = node.outside(vec![Modifier::FillMaxWidth]);
            // A word's own room before it hangs, so what a facet offers starts where its name does. A field has none.
            if facet.of_words() { node.outside(vec![kit.flush_start()]) } else { node }
        };
        let mut lines = vec![under(Facet::Card, 0.0, 4.0)];
        for facet in Facet::INDEX.into_iter().filter(shown) {
            let open = self.filling.open == Some(facet);
            lines.push(self.line(facet, open));
            if open {
                let mut offered = vec![under(facet, ABOVE, 8.0)];
                if self.ranks_too(facet) {
                    offered.push(kit.label(RANKS, true).with(Modifier::Padding(0, 0, 0, kit.px(8.0))));
                }
                let offered = Node::column(0, Bias::START, offered).with(Modifier::FillMaxWidth);
                lines.push(offered.outside(vec![Modifier::Named(format!("{}{UNDER}", self.prefix))]));
            }
        }
        let press = Press::new(format!("{}more", self.prefix));
        let more = if self.filling.more { "Show fewer" } else { "More filters" };
        let mut foot = vec![self.kit.action(more, ActionStyle::default()).pressing(press)];
        foot.extend(self.clears());
        lines.push(Node::row(self.kit.px(8.0), Bias::CENTER, foot).outside(vec![self.kit.flush_start()]));
        Node::column(0, Bias::START, lines)
    }

    /// A facet's line: its name, and what it asks, in medium when it asks anything.
    fn line(&self, facet: Facet, open: bool) -> Node {
        let kit = self.kit;
        let asks = self.asks(facet);
        let words = match &asks {
            Some(words) => format!("{words}\u{2026}"),
            None => format!("{}\u{2026}", facet.nothing()),
        };
        let role = if asks.is_some() { Role::TextMedium } else { Role::Text };
        let tone = if asks.is_some() || open { kit.colors.ink } else { kit.colors.quiet };
        let name = kit.label(facet.name(), !open).with(Modifier::Width(kit.px(tokens().grid.module as f32)));
        let said = kit.nu_text(&words, role, tone, Some(1), TextAlign::Left).weighted(1.0, true);
        let press = Press::labelled(
            format!("{}row:{}", self.prefix, facet.name()),
            format!("{}: {}", facet.name(), asks.as_deref().unwrap_or(facet.nothing())),
        );
        // Open, the caption would lie over what the line offers, and there is nothing more to say.
        let press = if open { press } else { press.caption("Choose") };
        Node::row(0, Bias::CENTER, vec![name, said]).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::HeightIn(kit.line(), INFINITY),
            Modifier::Press(press),
        ])
    }

    /// Whether a level asked of finds an Xyz monster of that rank as well, which someone after a level does not mean.
    fn ranks_too(&self, facet: Facet) -> bool {
        let f = self.filter;
        facet == Facet::Level && !f.levels.is_empty() && f.frames.is_empty() && f.extra_deck_only.is_none()
    }

    fn asks(&self, facet: Facet) -> Option<String> {
        asks(self.filter, facet, self.today)
    }
}

/// What a filter asks of a facet, in words; none for nothing. `today` is what a day it is asked from is told by.
fn asks(f: &CardFilter<'_>, facet: Facet, today: &str) -> Option<String> {
    {
        let some = |words: Vec<String>| (!words.is_empty()).then(|| words.join(", "));
        let numbers = |of: &[i32]| {
            let mut of = of.to_vec();
            of.sort_unstable();
            some(of.iter().map(i32::to_string).collect())
        };
        let sorted = |of: &[String]| {
            let mut of = of.to_vec();
            of.sort_by(|a, b| kotlin::compare(a, b));
            some(of)
        };
        let range = |range: &Option<RangeInclusive<i32>>| {
            range.as_ref().map(|range| match (*range.start(), *range.end()) {
                (low, high) if high >= MOST => format!("{low} or more"),
                (0, high) => format!("{high} or less"),
                (low, high) => format!("{low}\u{2013}{high}"),
            })
        };
        match facet {
            Facet::Card => None,
            Facet::Order => {
                let back = if f.reverse { ", reversed" } else { "" };
                (f.sort != CardSort::ENTRIES[0] || f.reverse).then(|| format!("{}{back}", f.sort.label()))
            }
            Facet::Rules => {
                let since = f.released_after.as_ref().map(|day| {
                    let named = MONTHS.iter().find(|(months, _)| months_before(today, *months).as_ref() == Some(day));
                    named.map_or_else(|| format!("Since {day}"), |(_, label)| (*label).to_string())
                });
                let words =
                    [f.legal_only.then(|| "Legal only".into()), f.not_yet_in_tcg.then(|| "Not yet in the TCG".into())];
                some(words.into_iter().chain([since]).flatten().collect())
            }
            Facet::Frame => some(f.frames.iter().map(|v| v.label().to_string()).collect()),
            Facet::Ability => some(f.abilities.iter().map(|v| v.label().to_string()).collect()),
            Facet::Attribute => some(f.attributes.iter().map(|v| attribute_words(*v).to_string()).collect()),
            Facet::Race => sorted(&f.races),
            Facet::Property => some(f.properties.clone()),
            Facet::Level => numbers(&f.levels),
            Facet::Link => numbers(&f.link_ratings),
            Facet::Scale => numbers(&f.scales),
            Facet::Arrows => {
                let glyphs =
                    LINK_ARROWS.iter().zip(GLYPHS).filter(|(name, _)| f.link_arrows.iter().any(|a| a == *name));
                some(glyphs.map(|(_, glyph)| glyph.to_string()).collect())
            }
            Facet::Atk => range(&f.atk_range),
            Facet::Def => range(&f.def_range),
            Facet::Points => range(&f.points),
            Facet::Effect => some(f.effects.iter().map(|v| v.label().to_string()).collect()),
            Facet::Archetype => sorted(&f.archetypes),
            Facet::Banlist => {
                let on = STATUSES.iter().filter(|(v, _)| f.ban_statuses.contains(v));
                some(on.map(|(_, label)| (*label).to_string()).collect())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_some_months_back_is_a_day_every_month_has() {
        assert_eq!(months_before("2026-12-23", 3).as_deref(), Some("2026-09-23"));
        assert_eq!(months_before("2026-12-31", 12).as_deref(), Some("2025-12-28"));
        assert_eq!(months_before("2026-02-10", 3).as_deref(), Some("2025-11-10"));
        assert_eq!(months_before("2026-01-01", 12).as_deref(), Some("2025-01-01"));
        assert_eq!(months_before("2026-1", 3), None);
    }

    /// Everything a press can ask, in words.
    fn asks(f: &CardFilter<'_>) -> String {
        let lists = format!(
            "{:?} {:?} {:?} {:?} {:?} {:?}",
            f.categories, f.attributes, f.races, f.levels, f.archetypes, f.ban_statuses
        );
        let more = format!(
            "{:?} {:?} {:?} {:?} {:?} {:?} {:?}",
            f.frames, f.abilities, f.properties, f.link_ratings, f.scales, f.link_arrows, f.effects
        );
        let ranges = format!("{:?} {:?} {:?} {:?}", f.atk_range, f.def_range, f.points, f.extra_deck_only);
        let rest = (f.sort, f.reverse, f.legal_only, &f.released_after, f.not_yet_in_tcg);
        format!("{lists}\n{more}\n{ranges}\n{rest:?}")
    }

    /// Every value of every facet, pressed on and off again: what the filter then asks, as Kotlin's fields write it.
    #[test]
    fn each_facet_pressed_asks_for_what_it_is_and_pressed_again_asks_nothing() {
        let day = "2026-12-23";
        let press = |filter: &CardFilter<'static>, name: &str| {
            Filling::default().chose(filter, day, name).unwrap_or_else(|| panic!("{name} is no facet"))
        };
        let none = CardFilter::NONE;
        let expected: Vec<(&str, CardFilter<'static>)> = vec![
            ("reverse", CardFilter { reverse: true, ..CardFilter::NONE }),
            ("legal", CardFilter { legal_only: true, ..CardFilter::NONE }),
            ("coming", CardFilter { not_yet_in_tcg: true, ..CardFilter::NONE }),
            ("since:0", CardFilter { released_after: Some("2026-09-23".into()), ..CardFilter::NONE }),
            ("since:1", CardFilter { released_after: Some("2025-12-23".into()), ..CardFilter::NONE }),
            ("card:1", CardFilter { categories: vec![CATEGORIES[1].0], ..CardFilter::NONE }),
            ("main", CardFilter { extra_deck_only: Some(false), ..CardFilter::NONE }),
            ("extra", CardFilter { extra_deck_only: Some(true), ..CardFilter::NONE }),
            ("frame:2", CardFilter { frames: vec![MonsterFrame::ENTRIES[2]], ..CardFilter::NONE }),
            ("ability:3", CardFilter { abilities: vec![MonsterAbility::ENTRIES[3]], ..CardFilter::NONE }),
            ("attribute:4", CardFilter { attributes: vec![ATTRIBUTES[4]], ..CardFilter::NONE }),
            ("race:Dragon", CardFilter { races: vec!["Dragon".into()], ..CardFilter::NONE }),
            ("property:1", CardFilter { properties: vec![ALL_PROPERTIES[1].into()], ..CardFilter::NONE }),
            ("level:7", CardFilter { levels: vec![7], ..CardFilter::NONE }),
            ("link:3", CardFilter { link_ratings: vec![3], ..CardFilter::NONE }),
            ("scale:0", CardFilter { scales: vec![0], ..CardFilter::NONE }),
            ("arrow:5", CardFilter { link_arrows: vec![LINK_ARROWS[5].into()], ..CardFilter::NONE }),
            ("effect:6", CardFilter { effects: vec![EffectKind::ENTRIES[6]], ..CardFilter::NONE }),
            ("archetype:Made-up", CardFilter { archetypes: vec!["Made-up".into()], ..CardFilter::NONE }),
            ("ban:2", CardFilter { ban_statuses: vec![STATUSES[2].0], ..CardFilter::NONE }),
        ];
        for (name, asks) in &expected {
            let on = press(&none, name);
            assert_eq!(self::asks(&on), self::asks(asks), "{name}");
            assert_eq!(self::asks(&press(&on, name)), self::asks(&none), "{name} again");
        }
        // Three at once: a second value joins the first, one pressed again leaves the others, and the two decks are one choice.
        let two = press(&press(&none, "level:7"), "level:4");
        assert_eq!(two.levels, [7, 4]);
        assert_eq!(press(&two, "level:7").levels, [4]);
        assert_eq!(press(&press(&none, "main"), "extra").extra_deck_only, Some(true));
        assert_eq!(press(&press(&none, "since:0"), "since:1").released_after.as_deref(), Some("2025-12-23"));
        assert_eq!(press(&none, "order:1").sort, CardSort::ENTRIES[1]);
        for name in ["order:99", "card:3", "arrow:8", "nothing"] {
            assert!(Filling::default().chose(&none, day, name).is_none(), "{name}");
        }
    }

    /// What can be pressed on the open panel, each with what a press does.
    fn says(filter: &CardFilter<'static>, filling: &Filling, touch: bool, genesys: Option<i32>) -> Vec<String> {
        let placed = laid(filter, filling, touch, genesys, 300, as_whole);
        let captions = placed.presses().into_iter().map(|(press, _)| {
            format!("{} {}", press.name.trim_start_matches("p:"), press.caption.clone().unwrap_or_default())
        });
        captions.collect()
    }

    /// The panel over a small pool, drawn as `how` says, `width` pixels wide and as tall as it is.
    fn laid(
        filter: &CardFilter<'static>,
        filling: &Filling,
        touch: bool,
        genesys: Option<i32>,
        width: i32,
        how: impl Fn(&Panel<'_>) -> Node,
    ) -> neue_kit::layout::Placed {
        let named = |n: i32, archetype: &str| neue_core::model::card::Card {
            archetype: Some(archetype.into()),
            race: Some(if n == 1 { "Zombie" } else { "Aqua" }.into()),
            id: neue_core::model::card::CardId(n),
            name: format!("Made-up {n}"),
            type_name: "Effect Monster".into(),
            frame_type: "effect".into(),
            ..neue_core::model::card::Card::default()
        };
        let pool = CardIndex::build(vec![named(1, "Set Tale"), named(2, "Tale"), named(3, "tales"), named(4, "Other")]);
        laid_over(&pool, filter, filling, touch, genesys, width, how)
    }

    fn laid_over(
        index: &CardIndex,
        filter: &CardFilter<'static>,
        filling: &Filling,
        touch: bool,
        genesys: Option<i32>,
        width: i32,
        how: impl Fn(&Panel<'_>) -> Node,
    ) -> neue_kit::layout::Placed {
        let fonts = neue_kit::fonts::Fonts::new().expect("the fonts");
        let colors = neue_kit::tokens::tokens().colors(neue_kit::tokens::Look::Light, false);
        let kit = &Kit::new(fonts, *colors, 1.0).for_touch(touch);
        let rules = DeckRules { genesys_cap: genesys, ..DeckRules::default() };
        let panel = Panel { kit, index, filter, rules: &rules, today: "2026-12-23", filling, prefix: "p:" };
        neue_kit::layout::measure(&how(&panel), neue_kit::layout::Constraints::up_to(width, 100_000))
    }

    fn as_whole(panel: &Panel<'_>) -> Node {
        panel.draw()
    }

    fn as_index(panel: &Panel<'_>) -> Node {
        panel.index()
    }

    // ---- the index -------------------------------------------------------------------------------------------------

    /// The pool's width within its margins on a desk, and how much of its filters their box shows under its own margin
    /// (`FILTERS_MOST` less that).
    const WIDTH: i32 = 280;
    const IN_SIGHT: i32 = 376;

    /// The index's lines, in order: a facet's name and what it asks.
    fn index(filter: &CardFilter<'static>, filling: &Filling) -> Vec<(String, String)> {
        let placed = laid(filter, filling, false, None, WIDTH, as_index);
        let lines = placed.presses().into_iter().filter_map(|(press, _)| {
            press.name.strip_prefix("p:row:")?;
            press.label.as_ref()?.split_once(": ").map(|(name, asks)| (name.to_string(), asks.to_string()))
        });
        lines.collect()
    }

    fn opened(name: &str) -> Filling {
        let mut filling = Filling::default();
        assert!(filling.chose(&CardFilter::NONE, "2026-12-23", &format!("row:{name}")).is_none(), "nothing is asked");
        filling
    }

    /// The types of the game's own pool, by how many there are and how long their names are: made-up ones as long.
    fn types() -> Vec<String> {
        let long = [4, 5, 12, 6, 8, 5, 5, 4, 6, 4, 6, 7, 5, 7, 7, 4, 7, 11, 12, 7, 11, 7, 6, 12];
        long.iter().enumerate().map(|(i, n)| format!("{}{}", char::from(b'A' + i as u8), "o".repeat(n - 1))).collect()
    }

    /// How far down the index what `facet` offers ends once it is opened, over a pool of every type.
    fn ends(facet: Facet) -> i32 {
        let filling = opened(facet.name());
        let named = |(i, race): (usize, String)| neue_core::model::card::Card {
            race: Some(race),
            id: neue_core::model::card::CardId(900_000_001 + i as i32),
            type_name: "Effect Monster".into(),
            frame_type: "effect".into(),
            ..neue_core::model::card::Card::default()
        };
        let pool = CardIndex::build(types().into_iter().enumerate().map(named).collect());
        let placed = laid_over(&pool, &CardFilter::NONE, &filling, false, None, WIDTH, as_index);
        let own = |name: &str| !name.starts_with("p:row:") && !name.starts_with("p:card:") && !name.ends_with(":more");
        let own = |name: &str| own(name) && !["p:main", "p:extra", "p:more"].contains(&name);
        let ends = placed.presses().into_iter().filter(|(press, _)| own(&press.name)).map(|(_, at)| at[3]);
        ends.fold(0.0, f32::max).ceil() as i32
    }

    #[test]
    fn every_facet_asked_of_often_is_in_sight_at_once_and_so_is_what_one_offers() {
        let tall = |how: fn(&Panel<'_>) -> Node| {
            laid(&CardFilter::NONE, &Filling::default(), false, None, WIDTH, how).bounds.height
        };
        assert!(tall(as_index) <= IN_SIGHT, "{}", tall(as_index));
        // The open panel it was: more than three such boxes, one under another.
        assert!(tall(as_whole) > 3 * IN_SIGHT, "{}", tall(as_whole));
        let ends: Vec<(Facet, i32)> = Facet::INDEX.into_iter().filter(|f| f.often()).map(|f| (f, ends(f))).collect();
        assert!(ends.iter().all(|(_, end)| *end <= IN_SIGHT), "{ends:?}");
    }

    #[test]
    fn what_a_level_says_of_ranks_is_read_to_its_end() {
        let words = |panel: &Panel<'_>| panel.kit.label(RANKS, true);
        let words = laid(&CardFilter::NONE, &Filling::default(), false, None, 100_000, words).bounds.width;
        assert!(words <= WIDTH, "{words}");
    }

    #[test]
    fn one_facet_is_open_at_a_time_and_a_press_on_it_folds_it() {
        let offers = |filling: &Filling, part: &str| {
            let placed = laid(&CardFilter::NONE, filling, false, None, WIDTH, as_index);
            placed.presses().iter().filter(|(press, _)| press.name.starts_with(&format!("p:{part}:"))).count()
        };
        let mut filling = opened("Level or rank");
        assert_eq!((offers(&filling, "level"), offers(&filling, "attribute")), (14, 0));
        // A value chosen leaves it open for another.
        assert!(filling.chose(&CardFilter::NONE, "", "level:4").is_some());
        assert_eq!(offers(&filling, "level"), 14);
        filling.chose(&CardFilter::NONE, "", "row:Attribute");
        assert_eq!((offers(&filling, "level"), offers(&filling, "attribute")), (0, 7));
        filling.chose(&CardFilter::NONE, "", "row:Attribute");
        assert_eq!(offers(&filling, "attribute"), 0);
        // An archetype is typed, and its line gives its field the keys; another line takes them.
        filling.chose(&CardFilter::NONE, "", "row:Archetype");
        assert_eq!(filling.field(), Some(""));
        filling.chose(&CardFilter::NONE, "", "row:ATK");
        assert_eq!(filling.field(), None);
    }

    #[test]
    fn what_is_seldom_asked_is_behind_more_until_it_is_in_use() {
        let names = |filter: &CardFilter<'static>, filling: &Filling| -> Vec<String> {
            index(filter, filling).into_iter().map(|(name, _)| name).collect()
        };
        let often = names(&CardFilter::NONE, &Filling::default());
        let few = [
            "Kind of monster",
            "Attribute",
            "Level or rank",
            "Type",
            "ATK",
            "Effect",
            "Archetype",
            "Legal and new",
            "Order",
        ];
        assert_eq!(often, few);
        let mut filling = Filling::default();
        filling.chose(&CardFilter::NONE, "", "more");
        let all = names(&CardFilter::NONE, &filling);
        // All but the card's own words, over the lines, and points, which nobody counts here.
        assert_eq!(all.len(), Facet::ALL.len() - 2);
        assert_eq!(all.iter().collect::<std::collections::BTreeSet<_>>().len(), all.len(), "no two names alike");
        filling.chose(&CardFilter::NONE, "", "more");
        assert_eq!(names(&CardFilter::NONE, &filling), often);
        let scaled = CardFilter { scales: vec![8, 1], ..CardFilter::NONE };
        assert!(index(&scaled, &filling).contains(&("Pendulum scale".into(), "1, 8".into())));
        // With only Spells asked for, what a Spell is stands first, and nothing of a monster's.
        let spells = CardFilter { categories: vec![CardCategory::Spell], ..CardFilter::NONE };
        assert_eq!(names(&spells, &filling), ["Spell or trap", "Effect", "Archetype", "Legal and new", "Order"]);
    }

    /// Every facet a press can ask of says so on its line, and says nothing when nothing is asked.
    #[test]
    fn a_line_says_what_its_facet_asks() {
        let mut all = Filling::default();
        all.chose(&CardFilter::NONE, "", "more");
        let nothing = index(&CardFilter::NONE, &all);
        assert!(nothing.iter().all(|(name, asks)| asks == if name == "Order" { "Best match" } else { "Any" }));
        let cases: Vec<(&str, &str, CardFilter<'static>)> = vec![
            ("Kind of monster", "Ritual", CardFilter { frames: vec![MonsterFrame::ENTRIES[2]], ..CardFilter::NONE }),
            (
                "Attribute",
                "Dark, Fire",
                CardFilter { attributes: vec![Attribute::Dark, Attribute::Fire], ..CardFilter::NONE },
            ),
            ("Type", "Aqua, Zombie", CardFilter { races: vec!["Zombie".into(), "Aqua".into()], ..CardFilter::NONE }),
            ("Level or rank", "4, 7, 12", CardFilter { levels: vec![7, 12, 4], ..CardFilter::NONE }),
            ("Link rating", "2", CardFilter { link_ratings: vec![2], ..CardFilter::NONE }),
            ("ATK", "2500 or more", CardFilter { atk_range: Some(2500..=MOST), ..CardFilter::NONE }),
            ("DEF", "1200 or less", CardFilter { def_range: Some(0..=1200), ..CardFilter::NONE }),
            ("ATK", "100 or less", CardFilter { atk_range: Some(0..=100), ..CardFilter::NONE }),
            ("Archetype", "Set Tale", CardFilter { archetypes: vec!["Set Tale".into()], ..CardFilter::NONE }),
            (
                "Legal and new",
                "Legal only, Last year",
                CardFilter { legal_only: true, released_after: Some("2025-12-23".into()), ..CardFilter::NONE },
            ),
            (
                "Legal and new",
                "Since 2020-01-01",
                CardFilter { released_after: Some("2020-01-01".into()), ..CardFilter::NONE },
            ),
            (
                "Banlist",
                "Forbidden, Semi-limited",
                CardFilter { ban_statuses: vec![BanStatus::SemiLimited, BanStatus::Forbidden], ..CardFilter::NONE },
            ),
            ("Order", "ATK", CardFilter { sort: CardSort::ENTRIES[2], ..CardFilter::NONE }),
            ("Order", "Best match, reversed", CardFilter { reverse: true, ..CardFilter::NONE }),
            (
                "Link arrows",
                "\u{2191}, \u{2192}",
                CardFilter { link_arrows: vec![LINK_ARROWS[4].into(), LINK_ARROWS[1].into()], ..CardFilter::NONE },
            ),
        ];
        for (name, asks, filter) in cases {
            let lines = index(&filter, &all);
            let on: Vec<_> =
                lines.iter().zip(&nothing).filter(|(line, before)| line != before).map(|(line, _)| line).collect();
            assert_eq!(on, [&(name.to_string(), asks.to_string())], "and no other line changes");
        }
    }

    #[test]
    fn a_facet_that_cannot_apply_is_not_there_and_a_value_chosen_says_it_clears() {
        let has = |said: &[String], name: &str| said.iter().any(|s| s == name);
        let all = says(&CardFilter::NONE, &Filling::default(), false, None);
        for name in ["main Filter", "extra Filter", "coming Filter", "ability:0 Filter", "race:Aqua Filter"] {
            assert!(has(&all, name), "{name} of {all:?}");
        }
        assert!(all.iter().position(|s| s == "race:Aqua Filter") < all.iter().position(|s| s == "race:Zombie Filter"));
        assert!(has(&all, "arrow:7 Filter") && has(&all, "scale:13 Filter") && has(&all, "link:6 Filter"));
        assert!(!all.iter().any(|s| s.starts_with("points") || s.starts_with("clear")));
        let monsters = CardFilter { categories: vec![CardCategory::Monster], ..CardFilter::NONE };
        let said = says(&monsters, &Filling::default(), false, None);
        assert!(!said.iter().any(|s| s.starts_with("property")) && has(&said, "level:0 Filter"));
        assert!(has(&said, "card:0 Clear") && said.iter().any(|s| s.starts_with("clear")));
        for only in [CardCategory::Spell, CardCategory::Trap] {
            let said =
                says(&CardFilter { categories: vec![only], ..CardFilter::NONE }, &Filling::default(), false, None);
            assert!(said.iter().any(|s| s.starts_with("property")), "{only:?}");
            assert!(!said.iter().any(|s| s.starts_with("level") || s.starts_with("atk")), "{only:?}");
        }
        let arrow = CardFilter { link_arrows: vec![LINK_ARROWS[4].into()], ..CardFilter::NONE };
        let said = says(&arrow, &Filling::default(), true, None);
        assert!(has(&said, "arrow:4 Clear") && has(&said, "arrow:3 Filter"));
        // Genesys points are asked where they are counted, or where the filter already asks of them.
        let counted = |s: &[String]| s.iter().any(|s| s.starts_with("points"));
        assert!(counted(&says(&CardFilter::NONE, &Filling::default(), false, Some(100))));
        assert!(counted(&says(
            &CardFilter { points: Some(0..=5), ..CardFilter::NONE },
            &Filling::default(),
            false,
            None
        )));
    }

    #[test]
    fn archetypes_are_offered_as_they_are_typed_those_beginning_with_it_first_after_those_chosen() {
        let mut filling = Filling::default();
        let archetypes = |said: Vec<String>| -> Vec<String> {
            said.into_iter().filter_map(|s| s.strip_prefix("archetype:").map(str::to_string)).collect()
        };
        assert!(archetypes(says(&CardFilter::NONE, &filling, false, None)).is_empty(), "nothing typed offers nothing");
        filling.said.insert("archetype".into(), " tale ".into());
        let offered = archetypes(says(&CardFilter::NONE, &filling, false, None));
        assert_eq!(offered, ["Tale Filter", "tales Filter", "Set Tale Filter"]);
        let chosen = CardFilter { archetypes: vec!["tales".into(), "Other".into()], ..CardFilter::NONE };
        let offered = archetypes(says(&chosen, &filling, false, None));
        assert_eq!(offered, ["Other Clear", "tales Clear", "Tale Filter", "Set Tale Filter"]);
    }

    fn typed(filling: &mut Filling, filter: &mut CardFilter<'static>, name: &str, words: &str) {
        assert!(filling.chose(filter, "", name).is_none(), "a field pressed changes nothing");
        let (took, next) = filling.takes(filter, &Input::Typed(words));
        assert!(took);
        if let Some(next) = next {
            *filter = next;
        }
    }

    #[test]
    fn a_range_is_what_its_two_fields_say_and_an_open_end_is_open() {
        let (mut filling, mut filter) = (Filling::default(), CardFilter::NONE);
        typed(&mut filling, &mut filter, "atk:low", "2a50 0");
        assert_eq!((filling.field(), filter.atk_range.clone()), (Some("2500"), Some(2500..=MOST)));
        typed(&mut filling, &mut filter, "atk:high", "3000");
        assert_eq!(filter.atk_range, Some(2500..=3000));
        typed(&mut filling, &mut filter, "points:high", "1234567");
        assert_eq!(filter.points, Some(0..=12345));
        for _ in 0..5 {
            let (_, next) = filling.takes(&filter, &Input::Key("backspace", false, false, false));
            filter = next.unwrap_or(filter);
        }
        assert_eq!((filter.points.clone(), filter.active_facet_count()), (None, 1));
        let cleared = filling.chose(&filter, "", "clear").expect("another");
        assert_eq!((cleared.atk_range, filling.says("atk:low")), (None, ""), "and its fields are");
        assert_eq!(filling.field(), None);
        assert!(!filling.takes(&filter, &Input::Typed("1")).0, "no field has the keys");
        typed(&mut filling, &mut filter, "def:high", "1200");
        assert_eq!((filter.def_range.clone(), filling.says("def:high")), (Some(0..=1200), "1200"));
        // What another part of the page asked is what its fields say, an open end as nothing.
        let asked = CardFilter { atk_range: Some(0..=1500), points: Some(3..=MOST), ..CardFilter::NONE };
        let fresh = Filling::default();
        let says = |part: &str| (shown(&asked, part, "low", &fresh), shown(&asked, part, "high", &fresh));
        assert_eq!(says("atk"), (String::new(), "1500".into()));
        assert_eq!(says("points"), ("3".into(), String::new()));
        assert_eq!(says("def"), (String::new(), String::new()));
        // An archetype being typed offers, and asks nothing until one is pressed.
        typed(&mut filling, &mut filter, "archetype", "ta");
        assert_eq!((filling.field(), filling.says("archetype"), filter.archetypes.len()), (Some("ta"), "ta", 0));
        // Enter leaves the field.
        assert!(filling.chose(&filter, "", "atk:low").is_none());
        assert!(filling.takes(&filter, &Input::Key("enter", false, false, false)).0 && filling.field().is_none());
        assert!(filling.chose(&filter, "", "def:high").is_none());
        // Cleared from elsewhere, the field being written lets go too; one still empty is kept.
        filling.follow(&CardFilter::NONE);
        assert_eq!((filling.field(), filling.says("def:high")), (None, ""));
        assert!(filling.chose(&CardFilter::NONE, "", "def:low").is_none());
        filling.follow(&CardFilter::NONE);
        assert_eq!(filling.field(), Some(""));
    }
}
