//! Every way to narrow the pool (`Filters.kt`'s `FilterPanel`), a facet a row: the pool's own under its search, and the search
//! pop-out's, always open. It keeps nothing of the search: a press says the filter that comes of it. What is being typed in
//! it is its [`Filling`]'s.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::ops::RangeInclusive;

use neue_core::deck::deck_rules::DeckRules;
use neue_core::input::touch_metrics::CHIP_GAP;
use neue_core::kotlin;
use neue_core::model::card::{Attribute, BanStatus, CardCategory};
use neue_core::search::card_filter::{ALL_PROPERTIES, CardFilter, CardSort, LINK_ARROWS, MonsterAbility, MonsterFrame};
use neue_core::search::card_index::CardIndex;
use neue_core::search::effect_kinds::EffectKind;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;

use crate::desk::Input;
use crate::inspector::attribute_words;
use crate::parts::{self, Writing, Wrote, figures};
use crate::shell::Field;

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
}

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

    /// Hands the field that has the keys to `change` (`Dialog::edits`).
    pub(crate) fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    /// What the field being written is called.
    pub(crate) fn written(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.name.as_str())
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
            // Thousands of cards, some twenty-five races: each is asked about once, and only they are sorted.
            let mut races: HashSet<&String> = HashSet::new();
            for card in index.cards() {
                if let Some(race) = card.race.as_ref().filter(|race| !races.contains(race))
                    && card.category() == CardCategory::Monster
                    && !kotlin::is_blank(race)
                {
                    races.insert(race);
                }
            }
            let mut races: Vec<String> = races.into_iter().cloned().collect();
            races.sort_by(|a, b| kotlin::compare(a, b));
            *kept = Some((at, races));
        }
        kept.as_ref().map(|(_, races)| races.clone()).unwrap_or_default()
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
                writing.kept(figures(writing.field.text(), 5));
                let words = writing.field.text().to_string();
                let other = if name.ends_with("low") { "high" } else { "low" };
                let beside = shown(filter, &part, other, self);
                self.said.insert(name, words);
                self.said.insert(format!("{part}:{other}"), beside);
                let bound = |end: &str| kotlin::to_int_or_null(self.says(&format!("{part}:{end}")));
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

    fn facet(&self, label: &str, content: Node) -> Node {
        Node::column(self.kit.px(6.0), Bias::START, vec![self.kit.label(label, true), content])
    }

    /// A facet's values, wrapping.
    fn chips(&self, label: &str, chips: impl IntoIterator<Item = Node>) -> Node {
        self.facet(label, Node::flow(self.gap(), Along::Start, self.gap(), chips.into_iter().collect()))
    }

    /// One value of a facet: a size down on the desk, since a row holds a dozen.
    fn chip(&self, name: impl std::fmt::Display, label: &str, on: bool) -> Node {
        self.chip_told(name, label, on, None)
    }

    /// The same, called `told` by whoever hears it where its words are a sign.
    fn chip_told(&self, name: impl std::fmt::Display, label: &str, on: bool, told: Option<&str>) -> Node {
        let press = Press::new(format!("{}{name}", self.prefix)).caption(if on { "Clear" } else { "Filter" });
        let press = Press { called: told.map(str::to_string), ..press };
        let tag = self.kit.tag(label, on, None);
        let tag = if self.kit.touch { tag } else { tag.outside(vec![Modifier::Height(self.kit.px(24.0))]) };
        tag.pressing(press)
    }

    fn field(&self, name: &str, width: f32, placeholder: &str, says: &str) -> Node {
        let (said, caret) = parts::written(self.filling.writing.as_ref(), name, says);
        self.kit.dense_typed(said, placeholder, caret).outside(vec![
            Modifier::Width(self.kit.px(width)),
            Modifier::Press(Press::field(format!("{}{name}", self.prefix))),
        ])
    }

    /// Between two numbers, either left blank for no bound.
    fn range(&self, label: &str, part: &str) -> Node {
        let end = |end: &str, placeholder: &str| {
            let name = format!("{part}:{end}");
            self.field(&name, 72.0, placeholder, &shown(self.filter, part, end, self.filling))
        };
        let ends = vec![end("low", "From"), self.kit.words("\u{2013}", false, true), end("high", "To")];
        self.facet(label, Node::row(self.kit.px(8.0), Bias::CENTER, ends))
    }

    /// The link arrows as they stand round a Link card, every one chosen required.
    fn arrows(&self) -> Node {
        let (size, gap) = (self.kit.px(26.0), self.kit.px(2.0));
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
        self.facet("Link arrows \u{b7} every one chosen", Node::column(gap, Bias::START, rows))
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
        let chips = Node::flow(self.gap(), Along::Start, self.gap(), chips);
        self.facet("Archetype", Node::column(self.kit.px(6.0), Bias::START, vec![field, chips]))
    }

    /// The whole of it: facets that cannot apply are not there, so with Spell chosen the monsters' go.
    pub(crate) fn draw(&self) -> Node {
        let f = self.filter;
        let has = |category| f.categories.is_empty() || f.categories.contains(&category);
        let monsters = has(CardCategory::Monster);
        let mut facets = Vec::new();
        let mut order: Vec<Node> = CardSort::ENTRIES
            .iter()
            .enumerate()
            .map(|(i, sort)| self.chip(format_args!("order:{i}"), sort.label(), f.sort == *sort))
            .collect();
        order.push(self.chip_told(
            "reverse",
            if f.reverse { "\u{2191} Reversed" } else { "\u{2193}" },
            f.reverse,
            Some("Reversed"),
        ));
        facets.push(self.chips("Order", order));
        let mut rules = vec![
            self.chip("legal", "Legal only", f.legal_only),
            self.chip("coming", "Not yet in the TCG", f.not_yet_in_tcg),
        ];
        for (i, (months, label)) in MONTHS.iter().enumerate() {
            if let Some(day) = months_before(self.today, *months) {
                rules.push(self.chip(format_args!("since:{i}"), label, f.released_after == Some(day)));
            }
        }
        facets.push(self.chips(&format!("The rules in force \u{b7} {}", self.rules.short(None)), rules));
        if self.rules.genesys_cap.is_some() || f.points.is_some() {
            facets.push(self.range("Genesys points", "points"));
        }
        let mut cards: Vec<Node> = CATEGORIES
            .iter()
            .enumerate()
            .map(|(i, (value, label))| self.chip(format_args!("card:{i}"), label, f.categories.contains(value)))
            .collect();
        cards.push(self.chip("main", "Main deck", f.extra_deck_only == Some(false)));
        cards.push(self.chip("extra", "Extra deck", f.extra_deck_only == Some(true)));
        facets.push(self.chips("Card", cards));
        if monsters {
            let frames = MonsterFrame::ENTRIES.iter().enumerate();
            let frames = frames.map(|(i, v)| self.chip(format_args!("frame:{i}"), v.label(), f.frames.contains(v)));
            facets.push(self.chips("Monster type", frames));
            let abilities = MonsterAbility::ENTRIES.iter().enumerate();
            let abilities =
                abilities.map(|(i, v)| self.chip(format_args!("ability:{i}"), v.label(), f.abilities.contains(v)));
            facets.push(self.chips("Ability", abilities));
            let attributes = ATTRIBUTES.iter().enumerate();
            let attributes = attributes
                .map(|(i, v)| self.chip(format_args!("attribute:{i}"), attribute_words(*v), f.attributes.contains(v)));
            facets.push(self.chips("Attribute", attributes));
            let races = self.filling.races(self.index);
            let races = races.iter().map(|race| self.chip(format_args!("race:{race}"), race, f.races.contains(race)));
            facets.push(self.chips("Type", races));
        }
        if has(CardCategory::Spell) || has(CardCategory::Trap) {
            let properties = ALL_PROPERTIES.iter().enumerate();
            let on = |p: &str| f.properties.iter().any(|kept| kept == p);
            facets.push(self.chips(
                "Spell and trap property",
                properties.map(|(i, p)| self.chip(format_args!("property:{i}"), p, on(p))),
            ));
        }
        if monsters {
            let numbers = |label: &str, part: &str, of: std::ops::RangeInclusive<i32>, chosen: &[i32]| {
                let chips: Vec<Node> =
                    of.map(|n| self.chip(format_args!("{part}:{n}"), &n.to_string(), chosen.contains(&n))).collect();
                self.chips(label, chips)
            };
            facets.push(numbers("Level or rank", "level", 0..=13, &f.levels));
            facets.push(numbers("Link rating", "link", 1..=6, &f.link_ratings));
            facets.push(numbers("Pendulum scale", "scale", 0..=13, &f.scales));
            facets.push(self.arrows());
            facets.push(self.range("ATK", "atk"));
            facets.push(self.range("DEF", "def"));
        }
        let effects = EffectKind::ENTRIES.iter().enumerate();
        let effects = effects.map(|(i, v)| self.chip(format_args!("effect:{i}"), v.label(), f.effects.contains(v)));
        facets.push(self.chips("Effect \u{b7} every one chosen", effects));
        facets.push(self.archetypes());
        let statuses = STATUSES.iter().enumerate();
        let statuses =
            statuses.map(|(i, (v, label))| self.chip(format_args!("ban:{i}"), label, f.ban_statuses.contains(v)));
        facets.push(self.chips("Banlist", statuses));
        let active = f.active_facet_count();
        if active > 0 {
            let words = format!("Clear {active} filter{}", if active == 1 { "" } else { "s" });
            let clear = self.kit.action(&words, ActionStyle::default());
            facets.push(
                clear.pressing(Press::new(format!("{}clear", self.prefix))).outside(vec![self.kit.flush_start()]),
            );
        }
        Node::column(self.kit.px(14.0), Bias::START, facets)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_core::model::card::{Card, CardId};

    #[test]
    fn a_day_some_months_back_is_a_day_every_month_has() {
        assert_eq!(months_before("2026-12-23", 3).as_deref(), Some("2026-09-23"));
        assert_eq!(months_before("2026-12-31", 12).as_deref(), Some("2025-12-28"));
        assert_eq!(months_before("2026-02-10", 3).as_deref(), Some("2025-11-10"));
        assert_eq!(months_before("2026-01-01", 12).as_deref(), Some("2025-01-01"));
        assert_eq!(months_before("2026-1", 3), None);
    }

    /// Every monster's race once, in Kotlin's order, and none that only a Spell has, whichever comes first.
    #[test]
    fn the_races_are_the_monsters() {
        let card = |id: i32, kind: &str, race: Option<&str>| Card {
            id: CardId(id),
            type_name: kind.to_string(),
            race: race.map(str::to_string),
            ..Card::default()
        };
        let cards = vec![
            card(900_000_001, "Spell Card", Some("Normal")),
            card(900_000_002, "Effect Monster", Some("Zombie")),
            card(900_000_003, "Effect Monster", Some("aqua")),
            card(900_000_004, "Spell Card", Some("Divine")),
            card(900_000_005, "Normal Monster", Some("Divine")),
            card(900_000_006, "Effect Monster", Some("Zombie")),
            card(900_000_007, "Effect Monster", Some(" ")),
            card(900_000_008, "Effect Monster", None),
            card(900_000_009, "Effect Monster", Some("Dragon")),
        ];
        assert_eq!(Filling::default().races(&CardIndex::build(cards)), ["Divine", "Dragon", "Zombie", "aqua"]);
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

    /// The words of `node`, with the values in medium ink marked.
    fn says(filter: &CardFilter<'static>, filling: &Filling, touch: bool, genesys: Option<i32>) -> Vec<String> {
        let fonts = neue_kit::fonts::Fonts::new().expect("the fonts");
        let colors = neue_kit::tokens::tokens().colors(neue_kit::tokens::Look::Light, false);
        let kit = &Kit::new(fonts, *colors, 1.0).for_touch(touch);
        let named = |n: i32, archetype: &str| neue_core::model::card::Card {
            archetype: Some(archetype.into()),
            race: Some(if n == 1 { "Zombie" } else { "Aqua" }.into()),
            id: neue_core::model::card::CardId(n),
            name: format!("Made-up {n}"),
            type_name: "Effect Monster".into(),
            frame_type: "effect".into(),
            ..neue_core::model::card::Card::default()
        };
        let index =
            CardIndex::build(vec![named(1, "Set Tale"), named(2, "Tale"), named(3, "tales"), named(4, "Other")]);
        let rules = DeckRules { genesys_cap: genesys, ..DeckRules::default() };
        let panel = Panel { kit, index: &index, filter, rules: &rules, today: "2026-12-23", filling, prefix: "p:" };
        let placed = neue_kit::layout::measure(&panel.draw(), neue_kit::layout::Constraints::up_to(300, 100_000));
        let captions = placed.presses().into_iter().map(|(press, _)| {
            format!("{} {}", press.name.trim_start_matches("p:"), press.caption.clone().unwrap_or_default())
        });
        captions.collect()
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
        // Each facet's values, and how many: none of Kotlin's is left out and none is made up.
        let many = |part: &str| all.iter().filter(|s| s.starts_with(part)).count();
        let counts =
            ["order:", "since:", "card:", "frame:", "ability:", "attribute:", "property:", "ban:", "effect:"].map(many);
        let of = [CardSort::ENTRIES.len(), 2, 3, MonsterFrame::ENTRIES.len(), MonsterAbility::ENTRIES.len(), 7];
        assert_eq!(counts[..6], of);
        assert_eq!(counts[6..], [ALL_PROPERTIES.len(), 4, EffectKind::ENTRIES.len()]);
        assert_eq!((many("level:"), many("link:"), many("scale:"), many("arrow:")), (14, 6, 14, 8));
        assert_eq!((many("race:"), many("reverse"), many("atk:"), many("def:")), (2, 1, 2, 2));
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
        let set = CardFilter {
            reverse: true,
            sort: CardSort::ENTRIES[1],
            released_after: Some("2026-09-23".into()),
            properties: vec![ALL_PROPERTIES[2].into()],
            levels: vec![4],
            ..CardFilter::NONE
        };
        let said = says(&set, &Filling::default(), false, None);
        let clears: Vec<&String> = said.iter().filter(|s| s.ends_with("Clear")).collect();
        assert_eq!(clears, ["order:1 Clear", "reverse Clear", "since:0 Clear", "property:2 Clear", "level:4 Clear"]);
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
