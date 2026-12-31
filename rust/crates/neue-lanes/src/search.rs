//! The builder's card search and filters' lanes, in the shape `ParitySearch.kt` wrote Kotlin's answers:
//! `search-query`, `effect-matching`, `effect-kinds`, `card-filter`, `card-index` and `card-likeness`, and the fuzzy
//! half of `text-matching` ([`fuzzy`]).
//!
//! A case names its pool and not its cards: [`POOL`] is the same made-up JSON text the exporter holds, and the
//! `card-filter` lane's `pool` cases hold the two readings of it to each other. Filters, rooms and rules are given as
//! the JSON a case writes, and read here as the exporter reads them.

use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;

use neue_core::deck::ban_source::{BanSource, Current, NoList};
use neue_core::deck::deck_rules::DeckRules;
use neue_core::kotlin;
use neue_core::model::card::{Attribute, BanStatus, Card, CardCategory, CardId, Format};
use neue_core::search::card_filter::{self, CardFilter, CardSort, MonsterAbility, MonsterFrame};
use neue_core::search::card_index::{CardIndex, SearchOutcome};
use neue_core::search::card_likeness::{self, Room};
use neue_core::search::effect_kinds::{self, EffectKind};
use neue_core::search::effect_matching;
use neue_core::search::search_query::{SearchQuery, SearchScope};
use neue_core::search::text_matching::{self, IndexOutOfBounds};
use neue_parity::{double_bits, sha256_hex};
use serde_json::{Value, json};

/// The made-up pool, as `ParitySearch.POOL` holds it. Keys left out are the card's defaults.
const POOL: &str = r#"[
{"id":10001,"name":"Ember Petal Wisp","type":"Tuner Effect Monster","frame":"effect","race":"Zombie","attr":"FIRE","atk":0,"def":1800,"level":3,"archetype":"Ember Petal","tcgBan":"LIMITED","tcg":"2020-03-01","ocg":"2019-12-01","formats":["TCG","OCG"],"points":10,"text":"(Quick Effect): When your opponent would add a card from their Deck to their hand, you can discard this card to negate that effect. You can use this effect of \"Ember Petal Wisp\" once per turn."},
{"id":10002,"name":"Ember Petal Lantern","type":"Effect Monster","frame":"effect","race":"Zombie","attr":"FIRE","atk":1200,"def":1000,"level":4,"archetype":"Ember Petal","tcg":"2021-05-01","ocg":"2021-01-15","formats":["TCG","OCG"],"points":0,"text":"If this card is Normal Summoned: You can add 1 \"Ember Petal\" monster from your Deck to your hand. You can only use this effect of \"Ember Petal Lantern\" once per turn."},
{"id":10003,"name":"Gloam Sentinel","type":"Effect Monster","frame":"effect","race":"Rock","attr":"EARTH","atk":2000,"def":2500,"level":6,"tcgBan":"FORBIDDEN","ocgBan":"SEMI_LIMITED","tcg":"2018-01-01","ocg":"2017-06-01","formats":["TCG","OCG"],"points":100,"text":"Cannot be destroyed by battle. Neither player can Special Summon monsters from the Extra Deck while you control this face-up card."},
{"id":10004,"name":"Orvek Bow Sovereign","type":"Link Effect Monster","frame":"link","race":"Fairy","attr":"LIGHT","atk":2400,"link":3,"arrows":["Top","Bottom-Left","Bottom-Right"],"tcg":"2019-04-01","ocg":"2019-01-01","formats":["TCG","OCG"],"points":30,"text":"2+ Effect Monsters\n(Quick Effect): Once per Chain, you can negate the activation of a monster effect your opponent activates."},
{"id":10005,"name":"Pale Conjurer","type":"Pendulum Effect Monster","frame":"effect_pendulum","race":"Spellcaster","attr":"DARK","atk":1500,"def":800,"level":4,"scale":8,"tcg":"2016-01-01","ocg":"2015-10-01","formats":["TCG","OCG"],"points":5,"text":"[ Pendulum Effect ]\nYou can destroy this card, and if you do, add 1 Spell from your Deck to your hand.\n[ Monster Effect ]\nIf this card is Special Summoned: You can draw 1 card."},
{"id":10006,"name":"Q/Q/Q Tide Lord","type":"XYZ Effect Monster","frame":"xyz","race":"Sea Serpent","attr":"WATER","atk":2500,"def":2000,"level":4,"alts":[10006,10106],"tcg":"2017-01-01","ocg":"2016-08-01","formats":["TCG","OCG"],"text":"2 Level 4 monsters\nOnce per turn: You can detach 1 material from this card; return 1 card your opponent controls to the hand."},
{"id":10007,"name":"Skyfold Wyrm","type":"Synchro Tuner Effect Monster","frame":"synchro","race":"Dragon","attr":"WIND","atk":3000,"def":2500,"level":8,"tcg":"2027-02-01","ocg":"2026-09-01","formats":["TCG","OCG"],"points":40,"text":"1 Tuner + 1+ non-Tuner monsters\nWhen this card is Synchro Summoned: You can banish 1 card on the field."},
{"id":10008,"name":"Amalgam Orchard","type":"Pendulum Effect Fusion Monster","frame":"fusion_pendulum","race":"Plant","attr":"EARTH","atk":2800,"def":2000,"level":8,"scale":1,"tcg":"2019-09-01","ocg":"2019-06-01","formats":["TCG","OCG"],"text":"2 Plant monsters\nCannot be targeted by card effects. Gain 1000 LP each time a Plant monster is destroyed."},
{"id":10009,"name":"Rite of the Hollow Moon","type":"Ritual Effect Monster","frame":"ritual","race":"Fiend","attr":"DARK","atk":2700,"def":1500,"level":7,"archetype":"Hollow Moon Rite","tcg":"2015-01-01","ocg":"2014-11-01","formats":["TCG","OCG"],"text":"You can Ritual Summon this card with \"Dawn and Dusk Rite\". Inflict 800 damage to your opponent."},
{"id":10010,"name":"Hillstone Herald","type":"Normal Monster","frame":"normal","race":"Warrior","attr":"EARTH","atk":1900,"def":1200,"level":4,"tcg":"2002-01-01","ocg":"2001-01-01","formats":["TCG","OCG"],"points":0,"text":"A herald carved from the first hill."},
{"id":10011,"name":"Mirrormote Moth","type":"Pendulum Normal Monster","frame":"normal_pendulum","race":"Insect","attr":"LIGHT","atk":1000,"def":1000,"level":4,"scale":2,"tcg":"2014-01-01","ocg":"2013-01-01","formats":["TCG","OCG"],"text":"Its wings show the hill as it was."},
{"id":10012,"name":"Flickermote Imp","type":"Flip Effect Monster","frame":"effect","race":"Fiend","attr":"DARK","atk":300,"def":500,"level":2,"tcg":"2003-01-01","ocg":"2002-01-01","formats":["TCG","OCG"],"text":"FLIP: Destroy 1 monster on the field."},
{"id":10013,"name":"Driftshade Wanderer","type":"\u017fpirit Effect Monster","frame":"effect","race":"Fiend","attr":"DARK","atk":1700,"def":0,"level":4,"tcg":"2004-01-01","ocg":"2003-01-01","formats":["TCG","OCG"],"text":"Cannot be Special Summoned. During the End Phase of the turn this card is Normal Summoned: Return it to the hand."},
{"id":10014,"name":"Twin Echo Knight","type":"Gem\u0131ni Effect Monster","frame":"effect","race":"Warrior","attr":"LIGHT","atk":1800,"def":1000,"level":4,"tcg":"2008-01-01","ocg":"2007-01-01","formats":["TCG","OCG"],"text":"This card is treated as a Normal Monster while face-up on the field or in the GY."},
{"id":10015,"name":"Inkblot Tooner","type":"TOON Effect Monster","frame":"effect","race":"Spellcaster","attr":"DARK","atk":1300,"level":4,"tcg":"2005-01-01","ocg":"2004-01-01","formats":["TCG","OCG"],"text":"Cannot attack the turn it is Normal Summoned."},
{"id":10016,"name":"Coupler Drone","type":"Union Effect Monster","frame":"effect","race":"Machine","attr":"EARTH","atk":1000,"def":1000,"level":3,"tcg":"2006-01-01","ocg":"2005-01-01","formats":["TCG","OCG"],"text":"Once per turn: You can equip this card to a Machine monster you control. It gains 500 ATK."},
{"id":10017,"name":"Lumen Archer","type":"Effect Monster","frame":"effect","race":"Warrior","attr":"LIGHT","atk":1600,"def":1000,"level":4,"tcg":"2010-01-01","ocg":"2009-01-01","formats":["TCG","OCG"],"points":0,"text":"When this card destroys a monster by battle: Draw 1 card."},
{"id":10018,"name":"Lumen Archer Girl","type":"Effect Monster","frame":"effect","race":"Warrior","attr":"LIGHT","atk":1600,"def":1200,"level":4,"tcg":"2011-01-01","ocg":"2010-01-01","formats":["TCG","OCG"],"text":"Gains 300 ATK for each Lumen Archer you control."},
{"id":10019,"name":"Lumen-Archer","type":"Effect Monster","frame":"effect","race":"Warrior","attr":"LIGHT","atk":1600,"def":900,"level":3,"tcg":"2012-01-01","ocg":"2011-01-01","formats":["TCG","OCG"],"text":"A second archer with the same name."},
{"id":10020,"name":"Runeward Speaker","type":"Link Effect Monster","frame":"link","race":"Cyberse","attr":"DARK","atk":2300,"link":4,"arrows":["Top","Bottom-Left","Bottom","Bottom-Right"],"alts":[10020,10120],"tcg":"2018-06-01","ocg":"2018-03-01","formats":["TCG","OCG"],"points":20,"text":"2+ Effect Monsters\nGains 500 ATK for each Link Material used for its Link Summon. Cannot be targeted by your opponent's card effects."},
{"id":10021,"name":"Dawn and Dusk Rite","type":"Spell Card","frame":"spell","race":"Ritual","tcg":"2015-01-01","ocg":"2014-11-01","formats":["TCG","OCG"],"text":"This card is used to Ritual Summon \"Rite of the Hollow Moon\". You must also Tribute monsters from your hand or field whose total Levels equal 7 or more."},
{"id":10022,"name":"Dawnmote Herald","type":"Effect Monster","frame":"effect","race":"Warrior","attr":"LIGHT","atk":1700,"def":1000,"level":4,"tcg":"2015-02-01","ocg":"2014-12-01","formats":["TCG","OCG"],"text":"You can add 1 \"Dawn and Dusk Rite\" from your Deck to your hand."},
{"id":10023,"name":"Dusk Courier","type":"Effect Monster","frame":"effect","race":"Fiend","attr":"DARK","atk":1000,"def":1000,"level":3,"tcg":"2015-03-01","ocg":"2015-01-01","formats":["TCG","OCG"],"text":"Send 1 card to the GY; add \"Dawn and Dusk Rite\" from your Deck."},
{"id":10024,"name":"Twilight Scribe","type":"Effect Monster","frame":"effect","race":"Spellcaster","attr":"LIGHT","atk":1200,"def":1200,"level":4,"tcg":"2015-04-01","ocg":"2015-02-01","formats":["TCG","OCG"],"text":"While this card is in the GY: you can banish 1 DAWN and 1 DUSK monster. The Hollow Moon Rite answers."},
{"id":10025,"name":"Pot of Quiet","type":"Spell Card","frame":"spell","race":"Normal","tcg":"2020-01-01","ocg":"2019-09-01","formats":["TCG","OCG"],"points":20,"text":"Draw 2 cards, then banish 3 cards from the top of your Deck."},
{"id":10026,"name":"Recall of the Tide","type":"Spell Card","frame":"spell","race":"Quick-Play","tcg":"2019-01-01","ocg":"2018-10-01","formats":["TCG","OCG"],"text":"Banish 1 monster from your opponent's GY; negate the effects of monsters with its name."},
{"id":10027,"name":"Sealed Gate of Quiet","type":"Trap Card","frame":"trap","race":"Continuous","tcg":"2009-01-01","ocg":"2008-01-01","formats":["TCG","OCG"],"text":"Neither player can activate Spell Cards."},
{"id":10028,"name":"Severance Seal","type":"Trap Card","frame":"trap","race":"Counter","tcg":"2009-02-01","ocg":"2008-02-01","formats":["TCG","OCG"],"text":"When a monster would be Special Summoned by your opponent: negate that Summon, then destroy it."},
{"id":10029,"name":"Quiet Impulse","type":"Trap Card","frame":"trap","race":"Normal","tcg":"2020-06-01","ocg":"2020-02-01","formats":["TCG","OCG"],"text":"Negate the effects of 1 face-up monster your opponent controls. While your field is empty, you can activate this card from your hand."},
{"id":10030,"name":"Verdmoss Field","type":"Spell Card","frame":"spell","race":"Field","tcg":"2007-01-01","ocg":"2006-01-01","formats":["TCG","OCG"],"text":"All Plant monsters gain 300 ATK."},
{"id":10031,"name":"Ironmote Gauntlet","type":"Spell Card","frame":"spell","race":"Equip","tcg":"2007-02-01","ocg":"2006-02-01","formats":["TCG","OCG"],"text":"The equipped monster gains 700 ATK."},
{"id":10032,"name":"Hollow Token","type":"Token","frame":"token","race":"Fiend","attr":"DARK","atk":0,"def":0,"level":1,"text":"This card can be used as a Hollow Token."},
{"id":10033,"name":"Ash-Fall Cinder","type":"Effect Monster","frame":"effect","race":"Pyro","attr":"FIRE","atk":1400,"def":600,"level":4,"alts":[10033,10150],"tcg":"2013-01-01","ocg":"2012-01-01","formats":["TCG","OCG"],"text":"If this card is sent to the GY: inflict 500 damage to your opponent."},
{"id":10034,"name":"Ash Fall Cinder","type":"Effect Monster","frame":"effect","race":"Pyro","attr":"FIRE","atk":1400,"def":600,"level":4,"alts":[10034,10150],"tcg":"2013-02-01","ocg":"2012-02-01","formats":["TCG","OCG"],"text":"If this card is sent to the GY: gain 500 LP."},
{"id":10035,"name":"Bright Vital \u00c9lan","type":"Effect Monster","frame":"effect","race":"Dragon","attr":"LIGHT","atk":2100,"def":1700,"level":6,"alts":[10035,10034],"tcg":"2022-01-01","ocg":"2021-09-01","formats":["TCG","OCG"],"text":"You can Special Summon this card from your hand."},
{"id":10036,"name":"Star\ud83d\ude00Gazer","type":"Effect Monster","frame":"effect","race":"Fairy","attr":"LIGHT","atk":800,"def":2000,"level":3,"tcg":"2023-01-01","ocg":"2022-09-01","formats":["TCG","OCG"],"text":"Neither player can target this card with card effects."},
{"id":10037,"name":"Coming Tide","type":"Effect Monster","frame":"effect","race":"Aqua","attr":"WATER","atk":1500,"def":1500,"level":4,"ocg":"2026-08-01","formats":["OCG"],"absent":["TCG"],"points":0,"text":"Your opponent cannot activate cards or effects in response to this card's activation."},
{"id":10038,"name":"Nearly Here","type":"Effect Monster","frame":"effect","race":"Aqua","attr":"WATER","atk":1500,"def":1400,"level":4,"tcg":"2026-12-20","ocg":"2026-06-01","formats":["TCG","OCG"],"text":"Your opponent cannot Special Summon monsters."},
{"id":10039,"name":"Uncharted Relic","type":"Spell Card","frame":"spell","race":"Normal","text":"Draw 1 card."},
{"id":10040,"name":"Abyssal Outlier","type":"Effect Monster","frame":"effect","race":"Fiend","attr":"DARK","atk":1,"def":1,"level":-2147483648,"text":"Destroy this card."},
{"id":10041,"name":"Zero Wisp","type":"Effect Monster","frame":"effect","race":"Fiend","attr":"DARK","atk":1,"def":1,"level":0,"text":"Destroy this card."},
{"id":10042,"name":"Ramshorn Beast","type":"Effect Monster","frame":"\ua7cbeffect","race":"Beast","attr":"EARTH","atk":1000,"def":1000,"level":4,"text":"Gains 100 ATK."},
{"id":10043,"name":"Ramshorn Echo","type":"Effect Monster","frame":"\u0264effect","race":"Beast","attr":"EARTH","atk":1000,"def":1000,"level":4,"text":"Gains 100 ATK."},
{"id":10044,"name":"Crooked Link","type":"Link Effect Monster","frame":"L\u0130NK","race":"Cyberse","attr":"DARK","atk":1000,"link":1,"arrows":["Bottom"],"text":"1 monster"},
{"id":10045,"name":"Cold Vital Engine","type":"Effect Monster","frame":"effect","race":"Machine","attr":"EARTH","atk":2100,"def":1700,"level":5,"archetype":"  ","tcg":"2022-02-01","ocg":"2021-10-01","formats":["TCG","OCG"],"text":"\u0130nk the Engine."},
{"id":10046,"name":"Star\uff21\uff21Gazer","type":"Effect Monster","frame":"effect","race":"Fairy","attr":"LIGHT","atk":800,"def":2000,"level":3,"tcg":"2023-01-01","ocg":"2022-09-01","formats":["TCG","OCG"],"text":"Neither player can target this card with card effects."}
]"#;

fn field<'a>(input: &'a Value, key: &str) -> &'a Value {
    input.get(key).unwrap_or_else(|| panic!("the input has no {key:?}: {input}"))
}

fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    field(input, key).as_str().unwrap_or_else(|| panic!("{key:?} is not text: {input}"))
}

fn int(input: &Value, key: &str) -> i32 {
    let wide = field(input, key).as_i64().unwrap_or_else(|| panic!("{key:?} is not a whole number: {input}"));
    i32::try_from(wide).unwrap_or_else(|_| panic!("{key:?} is not an Int: {input}"))
}

fn count(input: &Value, key: &str) -> usize {
    usize::try_from(int(input, key)).unwrap_or_else(|_| panic!("{key:?} is not a count: {input}"))
}

fn flag(input: &Value, key: &str) -> bool {
    field(input, key).as_bool().unwrap_or_else(|| panic!("{key:?} is not true or false: {input}"))
}

/// A key that may be left out or null.
fn given<'a>(input: &'a Value, key: &str) -> Option<&'a Value> {
    input.get(key).filter(|value| !value.is_null())
}

fn opt_text(input: &Value, key: &str) -> Option<String> {
    given(input, key).map(|value| value.as_str().unwrap_or_else(|| panic!("{key:?} is not text: {input}")).to_string())
}

fn opt_int(input: &Value, key: &str) -> Option<i32> {
    given(input, key).map(|_| int(input, key))
}

fn list<'a>(input: &'a Value, key: &str) -> &'a [Value] {
    given(input, key).map_or(&[], |value| value.as_array().unwrap_or_else(|| panic!("{key:?} is not a list: {input}")))
}

fn texts(input: &Value, key: &str) -> Vec<String> {
    list(input, key).iter().map(|item| item.as_str().expect("text").to_string()).collect()
}

fn ints(input: &Value, key: &str) -> Vec<i32> {
    list(input, key).iter().map(|item| i32::try_from(item.as_i64().expect("a whole number")).expect("an Int")).collect()
}

/// The value of an enum whose Kotlin name is `name`.
fn entry<T: Copy>(entries: &[T], name_of: impl Fn(T) -> &'static str, name: &str) -> T {
    entries.iter().copied().find(|e| name_of(*e) == name).unwrap_or_else(|| panic!("no value is named {name:?}"))
}

fn kinds_of(input: &Value, key: &str) -> Vec<EffectKind> {
    texts(input, key).iter().map(|name| entry(EffectKind::ENTRIES, EffectKind::name, name)).collect()
}

fn ids(cards: &[&Card]) -> Vec<i32> {
    cards.iter().map(|card| card.id.0).collect()
}

// -------------------------------------------------------------------------------------------------------------
// The pools.
// -------------------------------------------------------------------------------------------------------------

/// A card of the pool's JSON: `ParitySearch.cardOf`.
fn card_of(o: &Value) -> Card {
    Card {
        id: CardId(int(o, "id")),
        name: text(o, "name").to_string(),
        type_name: text(o, "type").to_string(),
        frame_type: text(o, "frame").to_string(),
        description: opt_text(o, "text").unwrap_or_default(),
        race: opt_text(o, "race"),
        attribute: opt_text(o, "attr").map_or(Attribute::Unknown, |a| Attribute::value_of(&a).expect("an attribute")),
        atk: opt_int(o, "atk"),
        def: opt_int(o, "def"),
        level: opt_int(o, "level"),
        link_value: opt_int(o, "link"),
        link_markers: texts(o, "arrows"),
        pendulum_scale: opt_int(o, "scale"),
        archetype: opt_text(o, "archetype"),
        tcg_ban_status: opt_text(o, "tcgBan")
            .map_or(BanStatus::Unlimited, |s| BanStatus::value_of(&s).expect("a status")),
        ocg_ban_status: opt_text(o, "ocgBan")
            .map_or(BanStatus::Unlimited, |s| BanStatus::value_of(&s).expect("a status")),
        alternate_ids: ints(o, "alts").into_iter().map(CardId).collect(),
        tcg_date: opt_text(o, "tcg"),
        ocg_date: opt_text(o, "ocg"),
        formats: texts(o, "formats"),
        genesys_points: opt_int(o, "points"),
        absent_from: texts(o, "absent").into_iter().collect::<BTreeSet<_>>(),
        ..Card::default()
    }
}

/// The main pool, read once: data the cases share, never an answer kept between them.
static MAIN: LazyLock<Vec<Card>> = LazyLock::new(|| {
    let read: Value = serde_json::from_str(POOL).expect("the pool is JSON");
    read.as_array().expect("the pool is a list").iter().map(card_of).collect()
});

fn main_pool() -> Vec<Card> {
    MAIN.clone()
}

/// Three hundred plain cards, `ParitySearch.many`.
fn many_pool() -> Vec<Card> {
    (1..=300)
        .map(|n| Card {
            id: CardId(n),
            name: format!("Test Card {n}"),
            type_name: "Effect Monster".to_string(),
            frame_type: "effect".to_string(),
            ..Card::default()
        })
        .collect()
}

fn pool(name: &str) -> Vec<Card> {
    match name {
        "main" => main_pool(),
        "many" => many_pool(),
        other => panic!("no pool {other:?}"),
    }
}

fn card_in(pool: &[Card], id: i32) -> &Card {
    pool.iter().find(|card| card.id.0 == id).unwrap_or_else(|| panic!("no card {id} in the pool"))
}

/// `ParitySearch.cardLine`: every field read, a tab between, `~` for none.
fn card_line(c: &Card) -> String {
    let num = |n: Option<i32>| n.map_or_else(|| "~".to_string(), |n| n.to_string());
    let words = |w: Option<&String>| w.map_or_else(|| "~".to_string(), Clone::clone);
    let joined = |items: Vec<String>| items.join(",");
    [
        c.id.0.to_string(),
        c.name.clone(),
        c.type_name.clone(),
        c.frame_type.clone(),
        c.description.clone(),
        words(c.race.as_ref()),
        c.attribute.name().to_string(),
        num(c.atk),
        num(c.def),
        num(c.level),
        num(c.link_value),
        joined(c.link_markers.clone()),
        num(c.pendulum_scale),
        words(c.archetype.as_ref()),
        c.tcg_ban_status.name().to_string(),
        c.ocg_ban_status.name().to_string(),
        joined(c.alternate_ids.iter().map(|id| id.0.to_string()).collect()),
        words(c.tcg_date.as_ref()),
        words(c.ocg_date.as_ref()),
        joined(c.formats.clone()),
        num(c.genesys_points),
        joined(c.absent_from.iter().cloned().collect()),
    ]
    .join("\t")
}

// -------------------------------------------------------------------------------------------------------------
// Lists, rules and filters by name, as the cases name them.
// -------------------------------------------------------------------------------------------------------------

/// `ParitySearch.listed`: the first card Forbidden, the Pot Limited, the rest Unlimited.
struct Listed;

impl BanSource for Listed {
    fn status_of(&self, card: &Card) -> BanStatus {
        match card.id.0 {
            10001 => BanStatus::Forbidden,
            10025 => BanStatus::Limited,
            _ => BanStatus::Unlimited,
        }
    }

    fn label(&self) -> Option<&str> {
        Some("Made-up Lists (TCG)")
    }
}

fn list_named(name: &str) -> Box<dyn BanSource> {
    match name {
        "listed" => Box::new(Listed),
        "none" => Box::new(NoList),
        "current OCG" => Box::new(Current(Format::Ocg)),
        other => panic!("no list {other:?}"),
    }
}

fn rules_named(name: &str) -> DeckRules {
    let day = |d: &str| Some(d.to_string());
    match name {
        "TCG" => DeckRules::default(),
        "OCG" => DeckRules { format: Format::Ocg, ..DeckRules::default() },
        "TCG then" => DeckRules { as_of: day("2019-06-01"), ..DeckRules::default() },
        "listed" => DeckRules {
            as_of: day("2021-01-01"),
            limits: Some(Box::new(Listed)),
            list_name: day("Made-up Lists (TCG)"),
            ..DeckRules::default()
        },
        "Genesys" => DeckRules { genesys_cap: Some(100), ..DeckRules::default() },
        "Genesys OCG" => DeckRules { format: Format::Ocg, genesys_cap: Some(100), ..DeckRules::default() },
        other => panic!("no rules {other:?}"),
    }
}

/// What a filter or a room names and borrows: made first, so the filter can borrow it.
struct Named {
    list: Option<Box<dyn BanSource>>,
    rules: Option<DeckRules>,
}

impl Named {
    fn of(o: &Value) -> Self {
        Self {
            list: opt_text(o, "banSource").map(|name| list_named(&name)),
            rules: opt_text(o, "rules").map(|name| rules_named(&name)),
        }
    }
}

fn range(o: &Value, key: &str) -> Option<std::ops::RangeInclusive<i32>> {
    given(o, key).map(|_| {
        let ends = ints(o, key);
        ends[0]..=ends[1]
    })
}

/// `ParitySearch.filterOf`: only what is set, the rest the defaults.
fn filter_of<'a>(o: &Value, named: &'a Named) -> CardFilter<'a> {
    let categories = [CardCategory::Monster, CardCategory::Spell, CardCategory::Trap, CardCategory::Other];
    CardFilter {
        categories: texts(o, "categories").iter().map(|n| named_category(&categories, n)).collect(),
        attributes: texts(o, "attributes").iter().map(|n| Attribute::value_of(n).expect("an attribute")).collect(),
        races: texts(o, "races"),
        levels: ints(o, "levels"),
        archetypes: texts(o, "archetypes"),
        ban_statuses: texts(o, "banStatuses").iter().map(|n| BanStatus::value_of(n).expect("a status")).collect(),
        atk_range: range(o, "atkRange"),
        def_range: range(o, "defRange"),
        extra_deck_only: given(o, "extraDeckOnly").map(|_| flag(o, "extraDeckOnly")),
        format: opt_text(o, "format").map_or(Format::Tcg, |f| if f == "OCG" { Format::Ocg } else { Format::Tcg }),
        frames: texts(o, "frames").iter().map(|n| entry(MonsterFrame::ENTRIES, MonsterFrame::name, n)).collect(),
        abilities: texts(o, "abilities")
            .iter()
            .map(|n| entry(MonsterAbility::ENTRIES, MonsterAbility::name, n))
            .collect(),
        properties: texts(o, "properties"),
        link_ratings: ints(o, "linkRatings"),
        scales: ints(o, "scales"),
        link_arrows: texts(o, "linkArrows"),
        effects: kinds_of(o, "effects"),
        sort: opt_text(o, "sort").map_or(CardSort::Relevance, |n| entry(CardSort::ENTRIES, CardSort::name, &n)),
        reverse: given(o, "reverse").is_some_and(|_| flag(o, "reverse")),
        only_ids: given(o, "onlyIds").map(|_| ints(o, "onlyIds")),
        ban_source: named.list.as_deref(),
        rules: named.rules.as_ref(),
        today: opt_text(o, "today").unwrap_or_default(),
        legal_only: given(o, "legalOnly").is_some_and(|_| flag(o, "legalOnly")),
        points: range(o, "points"),
        released_after: opt_text(o, "releasedAfter"),
        not_yet_in_tcg: given(o, "notYetInTcg").is_some_and(|_| flag(o, "notYetInTcg")),
        ranked: given(o, "ranked").map(|_| ints(o, "ranked")),
    }
}

fn named_category(entries: &[CardCategory], name: &str) -> CardCategory {
    entries.iter().copied().find(|c| c.name() == name).unwrap_or_else(|| panic!("no category {name:?}"))
}

fn facets_json(f: &CardFilter<'_>) -> Value {
    json!({ "activeFacetCount": f.active_facet_count(), "isActive": f.is_active() })
}

// -------------------------------------------------------------------------------------------------------------
// text-matching: the fuzzy half.
// -------------------------------------------------------------------------------------------------------------

/// `ParityJson.outcome` of a distance.
fn distance_outcome(result: Result<i32, IndexOutOfBounds>) -> Value {
    match result {
        Ok(d) => json!({ "ok": d }),
        Err(IndexOutOfBounds) => json!({ "throws": "ArrayIndexOutOfBoundsException" }),
    }
}

fn tokens_of(query: &str) -> Vec<String> {
    query.split(' ').filter(|word| !word.is_empty()).map(String::from).collect()
}

/// `text-matching`'s cases with an `op`: the bounded edit distance and the score, one at a time and swept.
pub fn fuzzy(input: &Value) -> Value {
    match text(input, "op") {
        "distance" => distance_outcome(text_matching::edit_distance_at_most(
            text(input, "a"),
            text(input, "b"),
            int(input, "max"),
        )),
        "distanceSweep" => {
            let (words, max) = (texts(input, "words"), int(input, "max"));
            let mut lines = String::new();
            let mut total: i64 = 0;
            for a in &words {
                for b in &words {
                    let d = text_matching::edit_distance_at_most(a, b, max).expect("a small bound never throws");
                    total += i64::from(d);
                    lines.push_str(&format!("{d}\n"));
                }
            }
            json!({ "total": total, "sha256": sha256_hex(lines.as_bytes()) })
        }
        "score" => {
            json!({ "score": text_matching::score(text(input, "name"), text(input, "query"), &texts(input, "tokens")) })
        }
        "scoreSweep" => {
            let mut lines = String::new();
            let mut hits = 0;
            for name in texts(input, "names") {
                for query in texts(input, "queries") {
                    match text_matching::score(&name, &query, &tokens_of(&query)) {
                        Some(score) => {
                            hits += 1;
                            lines.push_str(&format!("{score}\n"));
                        }
                        None => lines.push_str("-\n"),
                    }
                }
            }
            json!({ "hits": hits, "sha256": sha256_hex(lines.as_bytes()) })
        }
        other => panic!("no op {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// search-query
// -------------------------------------------------------------------------------------------------------------

/// `search-query`: what was typed, taken apart.
pub fn search_query(input: &Value) -> Value {
    match text(input, "op") {
        "scopes" => json!({ "names": SearchScope::ENTRIES.iter().map(|s| s.name()).collect::<Vec<_>>() }),
        "parse" => {
            let q = SearchQuery::parse(text(input, "raw"));
            json!({
                "normalized": q.normalized, "tokens": q.tokens, "phrases": q.phrases, "words": q.words,
                "partial": q.partial, "scope": q.scope.map(SearchScope::name), "isEmpty": q.is_empty(),
                "termCount": q.term_count(),
            })
        }
        other => panic!("no op {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// effect-matching
// -------------------------------------------------------------------------------------------------------------

/// `effect-matching`: the printed text searched, a run at a time and as a whole query.
pub fn effect_matching(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => json!({
            "PHRASE": effect_matching::PHRASE, "TERMS": effect_matching::TERMS, "MIN_LENGTH": effect_matching::MIN_LENGTH,
        }),
        "run" => json!({
            "contains": effect_matching::contains_run(text(input, "text"), text(input, "needle"), flag(input, "prefix")),
        }),
        "score" => json!({
            "score": effect_matching::score(text(input, "text"), &SearchQuery::parse(text(input, "query"))),
        }),
        other => panic!("no op {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// effect-kinds
// -------------------------------------------------------------------------------------------------------------

/// A made-up card of a kind and a text, as `ParitySearch.effectKinds` makes one.
fn printed(input: &Value) -> Card {
    Card {
        type_name: text(input, "type").to_string(),
        frame_type: "effect".to_string(),
        description: text(input, "text").to_string(),
        ..Card::default()
    }
}

/// The one departure from Kotlin's answers about what a card does (improvement 89): "cannot Special Summon", "cannot be Normal or Special
/// Summoned" and "if this card is Special Summoned" (B1469) are Special Summoning to Kotlin, and to us they are not. Whether Kotlin says it of `card` where we do not.
pub(crate) fn only_kotlin_summons(card: &Card) -> bool {
    let mut text = kotlin::lowercase(&card.description);
    for said in ["cannot be", "must first be", "must be", "can only be", "can be"] {
        text = text.replace(&format!("{said} special summoned"), "");
    }
    text.contains("special summon") && !effect_kinds::of(card).contains(&EffectKind::SpecialSummon)
}

/// The pool as Kotlin reads it, for what goes through the whole of it: a comma before the summon of each such card, by which ours takes it for
/// one as well. A comma is no word, so that nothing else is read otherwise.
fn pool_as_kotlin(mut pool: Vec<Card>) -> Vec<Card> {
    for card in pool.iter_mut().filter(|card| only_kotlin_summons(card)) {
        card.description = card
            .description
            .replace(" Special Summon", ", Special Summon")
            .replace(" special summon", ", special summon");
        assert!(!only_kotlin_summons(card), "{}", card.description);
    }
    pool
}

/// What `card` does as Kotlin reads it: ours, and that one put back in its place.
fn kinds_as_kotlin(card: &Card, ours: &[EffectKind]) -> Vec<EffectKind> {
    let put = only_kotlin_summons(card);
    EffectKind::ENTRIES.iter().copied().filter(|k| ours.contains(k) || put && *k == EffectKind::SpecialSummon).collect()
}

fn profile_as_kotlin(card: &Card) -> card_likeness::Profile {
    let ours = card_likeness::profile(card);
    card_likeness::Profile { kinds: kinds_as_kotlin(card, &ours.kinds), ..ours }
}

/// `effect-kinds`: what a card does, read off its text.
pub fn effect_kinds(input: &Value) -> Value {
    match text(input, "op") {
        "kinds" => {
            json!({ "kinds": EffectKind::ENTRIES.iter().map(|k| json!([k.name(), k.label()])).collect::<Vec<_>>() })
        }
        "of" => {
            let card = printed(input);
            let kinds = kinds_as_kotlin(&card, &effect_kinds::of(&card));
            json!({ "kinds": kinds.iter().map(|k| k.name()).collect::<Vec<_>>() })
        }
        "hasAll" => json!({ "hasAll": effect_kinds::has_all(&printed(input), &kinds_of(input, "kinds")) }),
        other => panic!("no op {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// card-filter
// -------------------------------------------------------------------------------------------------------------

fn labelled<T: Copy>(entries: &[T], name: fn(T) -> &'static str, label: fn(T) -> &'static str) -> Value {
    entries.iter().map(|e| json!([name(*e), label(*e)])).collect()
}

/// `card-filter`: which cards a filter lets through, in what order, and what a filter keeps when it is cleared.
pub fn card_filter(input: &Value) -> Value {
    let main = pool_as_kotlin(main_pool());
    let passing =
        |f: &CardFilter<'_>| main.iter().filter(|card| f.matches(card)).map(|card| card.id.0).collect::<Vec<_>>();
    match text(input, "op") {
        "pool" => {
            let index = CardIndex::build(pool(text(input, "pool")));
            let lines: Vec<String> = index.cards().iter().map(card_line).collect();
            json!({ "cards": index.size(), "sha256": sha256_hex(lines.join("\n").as_bytes()) })
        }
        "constants" => json!({
            "frames": labelled(MonsterFrame::ENTRIES, MonsterFrame::name, MonsterFrame::label),
            "abilities": labelled(MonsterAbility::ENTRIES, MonsterAbility::name, MonsterAbility::label),
            "sorts": labelled(CardSort::ENTRIES, CardSort::name, CardSort::label),
            "spell": card_filter::SPELL_PROPERTIES, "trap": card_filter::TRAP_PROPERTIES, "all": card_filter::ALL_PROPERTIES,
            "linkArrows": card_filter::LINK_ARROWS, "none": facets_json(&CardFilter::NONE),
        }),
        "matches" => {
            let o = field(input, "filter");
            let named = Named::of(o);
            let f = filter_of(o, &named);
            json!({ "matches": passing(&f), "facets": facets_json(&f) })
        }
        "cleared" => {
            let o = field(input, "filter");
            let named = Named::of(o);
            let f = filter_of(o, &named);
            let c = f.cleared();
            let only_ids = c.only_ids.clone().map(|mut ids| {
                ids.sort_unstable();
                ids
            });
            json!({
                "before": facets_json(&f),
                "cleared": {
                    "activeFacetCount": c.active_facet_count(), "format": c.format.name(), "sort": c.sort.name(),
                    "reverse": c.reverse, "onlyIds": only_ids, "today": c.today, "ranked": c.ranked,
                    "banSource": c.ban_source.is_some(), "rules": c.rules.is_some(), "matches": passing(&c),
                },
            })
        }
        "sort" => {
            let cards: Vec<&Card> = ints(input, "ids").into_iter().map(|id| card_in(&main, id)).collect();
            let sort = entry(CardSort::ENTRIES, CardSort::name, text(input, "sort"));
            json!({ "ids": ids(&sort.apply(cards, flag(input, "reverse"))) })
        }
        "ofType" => {
            let of = |c: &Card| {
                let f = CardFilter::of_type(c, Format::Ocg);
                json!([c.id.0, f.races.join(", "), f.properties.join(", "), f.format.name()])
            };
            json!({ "types": main.iter().map(of).collect::<Vec<_>>() })
        }
        "dates" => {
            let o = field(input, "filter");
            let named = Named::of(o);
            let f = filter_of(o, &named);
            let dates: Vec<Value> =
                main.iter().map(|c| json!([c.id.0, f.release_date(c), CardFilter::newest(c)])).collect();
            json!({ "dates": dates })
        }
        other => panic!("no op {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// card-index
// -------------------------------------------------------------------------------------------------------------

fn outcome_json(outcome: &SearchOutcome<'_>, asked: usize) -> Value {
    json!({
        "cards": ids(&outcome.cards), "matchCount": outcome.match_count, "effectMatchCount": outcome.effect_match_count,
        "truncated": outcome.truncated(), "asked": asked,
    })
}

/// `card-index`: the pool built, looked up and searched.
pub fn card_index(input: &Value) -> Value {
    match text(input, "op") {
        "build" => {
            let index = CardIndex::build(pool(text(input, "pool")));
            json!({ "size": index.size(), "races": index.races(), "archetypes": index.archetypes(), "levels": index.levels() })
        }
        "byId" => {
            let index = CardIndex::build(pool(text(input, "pool")));
            let found: Vec<Option<i32>> =
                ints(input, "ids").into_iter().map(|id| index.by_id(CardId(id)).map(|card| card.id.0)).collect();
            json!({ "found": found })
        }
        "byName" => {
            let index = CardIndex::build(pool(text(input, "pool")));
            let found: Vec<Option<i32>> =
                texts(input, "names").iter().map(|name| index.by_name(name).map(|card| card.id.0)).collect();
            json!({ "found": found })
        }
        "empty" => {
            let index = CardIndex::empty();
            let none = SearchOutcome::EMPTY;
            let searched = index.search("x", &CardFilter::NONE, SearchScope::Names, 120, || false);
            json!({
                "size": index.size(), "search": searched.match_count,
                "outcome": [none.cards.len(), none.match_count, none.effect_match_count, none.truncated()],
            })
        }
        "search" => {
            let index = CardIndex::build(pool(text(input, "pool")));
            let o = field(input, "filter");
            let named = Named::of(o);
            let filter = filter_of(o, &named);
            let scope = named_scope(text(input, "scope"));
            let cancel_after = given(input, "cancelAfter").map(|_| count(input, "cancelAfter"));
            let mut asked = 0;
            let outcome = index.search(text(input, "query"), &filter, scope, count(input, "limit"), || {
                let n = asked;
                asked += 1;
                cancel_after.is_some_and(|after| n >= after)
            });
            outcome_json(&outcome, asked)
        }
        other => panic!("no op {other:?}"),
    }
}

fn named_scope(name: &str) -> SearchScope {
    entry(SearchScope::ENTRIES, SearchScope::name, name)
}

// -------------------------------------------------------------------------------------------------------------
// card-likeness
// -------------------------------------------------------------------------------------------------------------

fn room_of<'a>(o: &Value, named: &'a Named) -> Room<'a> {
    let held: HashMap<CardId, i32> = list(o, "held")
        .iter()
        .map(|pair| {
            let pair = pair.as_array().expect("a pair");
            let n = |at: usize| i32::try_from(pair[at].as_i64().expect("a whole number")).expect("an Int");
            (CardId(n(0)), n(1))
        })
        .collect();
    Room {
        rules: named.rules.as_ref(),
        today: opt_text(o, "today").unwrap_or_default(),
        points_left: opt_int(o, "pointsLeft"),
        held,
    }
}

fn bits(value: f64) -> Value {
    double_bits(value)
}

/// A double as the bits' text alone, as the exporter writes a likeness beside its card.
fn bits_text(value: f64) -> Value {
    double_bits(value).get("bits").cloned().expect("bits")
}

/// `card-likeness`: profiles, their likeness, what a room admits and the cards most alike.
pub fn card_likeness(input: &Value) -> Value {
    let main = pool_as_kotlin(main_pool());
    let likeness = |a: &Card, b: &Card| card_likeness::score(&profile_as_kotlin(a), &profile_as_kotlin(b));
    match text(input, "op") {
        "constants" => json!({
            "KINDS": bits(card_likeness::KINDS), "FORM": bits(card_likeness::FORM), "STATS": bits(card_likeness::STATS),
            "ARCHETYPE": bits(card_likeness::ARCHETYPE), "TEXT": bits(card_likeness::TEXT),
        }),
        "shingles" => {
            let mut shingles: Vec<i64> = card_likeness::shingles(text(input, "text")).into_iter().collect();
            shingles.sort_unstable();
            json!({ "shingles": shingles })
        }
        "profile" => {
            let p = profile_as_kotlin(card_in(&main, int(input, "id")));
            json!({
                "kinds": p.kinds.iter().map(|k| k.name()).collect::<Vec<_>>(), "category": p.category.name(),
                "form": p.form, "level": p.level, "attribute": p.attribute, "race": p.race, "archetype": p.archetype,
                "shingles": p.shingles.len(), "name": p.name, "quoted": p.quoted,
            })
        }
        "score" => json!({ "score": bits(likeness(card_in(&main, int(input, "a")), card_in(&main, int(input, "b")))) }),
        "named" => {
            let archetype = Some(text(input, "archetype").to_string());
            let one =
                Card { type_name: "Effect Monster".into(), frame_type: "effect".into(), archetype, ..Card::default() };
            // The second departure: an archetype that owns the card it is named in is not met by Kotlin. As a longer word it is by neither.
            let its = text(input, "archetype").to_string() + "'s";
            let words = text(input, "text").replace(&its, &its.replace('\'', "x"));
            let other = Card {
                type_name: "Spell Card".into(),
                frame_type: "spell".into(),
                description: words,
                ..Card::default()
            };
            json!({ "score": bits(likeness(&one, &other)), "back": bits(likeness(&other, &one)) })
        }
        "scoreSweep" => {
            // Each card's profile once: a profile is a value of its card alone.
            let profiles: Vec<_> = main.iter().map(profile_as_kotlin).collect();
            let mut lines = String::new();
            for a in &profiles {
                for b in &profiles {
                    lines.push_str(bits_text(card_likeness::score(a, b)).as_str().expect("text"));
                    lines.push('\n');
                }
            }
            json!({ "pairs": main.len() * main.len(), "sha256": sha256_hex(lines.as_bytes()) })
        }
        "admits" => {
            let o = field(input, "room");
            let named = Named::of(o);
            let room = room_of(o, &named);
            json!({ "admits": main.iter().filter(|card| room.admits(card)).map(|card| card.id.0).collect::<Vec<_>>() })
        }
        "similar" => {
            let o = field(input, "room");
            let named = Named::of(o);
            let room = room_of(o, &named);
            let targets: Vec<&Card> = ints(input, "targets").into_iter().map(|id| card_in(&main, id)).collect();
            let floor =
                f64::from_bits(u64::from_str_radix(text(field(input, "floor"), "bits"), 16).expect("a double's bits"));
            let found = card_likeness::similar(&targets, &main, &room, count(input, "limit"), floor);
            json!({ "found": found.iter().map(|like| json!([like.card.id.0, bits_text(like.score)])).collect::<Vec<_>>() })
        }
        other => panic!("no op {other:?}"),
    }
}
