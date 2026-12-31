//! The deck's editing lanes, in the shape `ParityDeck.kt` wrote Kotlin's answers: `deck-editor`, `deck-history`,
//! `deck-sort` and `deck-marks`.
//!
//! A case names the pool and not its cards: [`POOL`] is the same made-up JSON text the exporter holds, and the
//! `deck-editor` lane's `pool` case holds the two readings of it to each other. A deck is text, `main|extra|side`, each
//! a list of passcodes less [`BASE`]; a long sweep is answered as its line count and the SHA-256 of its lines.

use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;

use neue_core::deck::ban_source::{BanSource, Current, NoList};
use neue_core::deck::card_marks::{CardFailures, CardMarks, CornerMark};
use neue_core::deck::deck_counts;
use neue_core::deck::deck_dependents::{self, Combo, Of, Play, StarterRow};
use neue_core::deck::deck_editor::{self, DeckEdit, RejectionReason};
use neue_core::deck::deck_grouping;
use neue_core::deck::deck_groups::DeckGroup;
use neue_core::deck::deck_history;
use neue_core::deck::deck_rules::DeckRules;
use neue_core::deck::deck_sorter::{self, SortMode};
use neue_core::deck::deck_statistics::DeckStatistics;
use neue_core::deck::deck_validator::{self, DeckIssue, DeckValidation, IssueSeverity};
use neue_core::deck::group_marks;
use neue_core::model::card::{Attribute, BanStatus, Card, CardId, Format};
use neue_core::model::deck::{Deck, DeckSection};
use neue_parity::sha256_hex;
use serde_json::{Value, json};

/// What every passcode of the pool is, less: `ParityDeck.BASE`.
const BASE: i32 = 900_000_000;

/// The day the rules are checked on when they name none: `ParityDeck.TODAY`.
const TODAY: &str = "2026-12-14";

/// The made-up pool, as `ParityDeck.POOL` holds it. Keys left out are the card's defaults.
const POOL: &str = r#"[
{"id":900000001,"name":"Made-up Ash Sprite","type":"Tuner Effect Monster","frame":"effect","race":"Zombie","attr":"FIRE","atk":0,"def":1800,"level":3,"archetype":"Made-up Ash","tcgBan":"LIMITED","alts":[900000001,900000101],"tcg":"2020-03-01","ocg":"2019-12-01","formats":["TCG","OCG"],"points":10},
{"id":900000002,"name":"Made-up Ash Lantern","type":"Effect Monster","frame":"effect","race":"Zombie","attr":"FIRE","atk":1200,"def":1000,"level":4,"archetype":"Made-up Ash","ocgBan":"LIMITED","tcg":"2021-05-01","ocg":"2021-01-15","formats":["TCG","OCG"],"points":0},
{"id":900000003,"name":"Made-up Gloam Sentinel","type":"Effect Monster","frame":"effect","race":"Rock","attr":"EARTH","atk":2000,"def":2500,"level":6,"tcgBan":"FORBIDDEN","ocgBan":"SEMI_LIMITED","tcg":"2018-01-01","ocg":"2017-06-01","formats":["TCG","OCG"],"points":100},
{"id":900000004,"name":"Made-up Bow Sovereign","type":"Link Effect Monster","frame":"link","race":"Fairy","attr":"LIGHT","atk":2400,"link":3,"tcg":"2019-04-01","ocg":"2019-01-01","formats":["TCG","OCG"],"points":30},
{"id":900000005,"name":"Made-up Pale Conjurer","type":"Pendulum Effect Monster","frame":"effect_pendulum","race":"Spellcaster","attr":"DARK","atk":1500,"def":800,"level":4,"scale":8,"tcg":"2016-01-01","ocg":"2015-10-01","formats":["TCG","OCG"],"points":5},
{"id":900000006,"name":"Made-up Tide Lord","type":"XYZ Effect Monster","frame":"xyz","race":"Sea Serpent","attr":"WATER","atk":2500,"def":2000,"level":4,"alts":[900000006,900000106],"tcgBan":"SEMI_LIMITED","tcg":"2017-01-01","ocg":"2016-08-01","formats":["TCG","OCG"]},
{"id":900000007,"name":"Made-up Skyfold Wyrm","type":"Synchro Tuner Effect Monster","frame":"synchro","race":"Dragon","attr":"WIND","atk":3000,"def":2500,"level":8,"tcg":"2027-02-01","ocg":"2026-09-01","formats":["TCG","OCG"],"points":40},
{"id":900000008,"name":"Made-up Orchard","type":"Pendulum Effect Fusion Monster","frame":"fusion_pendulum","race":"Plant","attr":"EARTH","atk":2800,"def":2000,"level":8,"scale":1,"tcg":"2019-09-01","ocg":"2019-06-01","formats":["TCG","OCG"]},
{"id":900000009,"name":"Made-up Hollow Rite","type":"Ritual Effect Monster","frame":"ritual","race":"Fiend","attr":"DARK","atk":2700,"def":1500,"level":7,"archetype":"Made-up Hollow","tcg":"2015-01-01","ocg":"2014-11-01","formats":["TCG","OCG"]},
{"id":900000010,"name":"Made-up Hill Herald","type":"Normal Monster","frame":"normal","race":"Warrior","attr":"EARTH","atk":1900,"def":1200,"level":4,"tcg":"2002-01-01","ocg":"2001-01-01","formats":["TCG","OCG"],"points":0},
{"id":900000011,"name":"Made-up Quiet Pot","type":"Spell Card","frame":"spell","race":"Normal","archetype":"Made-up Hollow","tcgBan":"SEMI_LIMITED","ocgBan":"LIMITED","tcg":"2020-01-01","ocg":"2019-09-01","formats":["TCG","OCG"],"points":20},
{"id":900000012,"name":"Made-up Recall","type":"Spell Card","frame":"spell","race":"Quick-Play","tcg":"2019-01-01","ocg":"2018-10-01","formats":["TCG","OCG"]},
{"id":900000013,"name":"Made-up Sealed Gate","type":"Trap Card","frame":"trap","race":"Continuous","ocgBan":"FORBIDDEN","tcg":"2009-01-01","ocg":"2008-01-01","formats":["TCG","OCG"]},
{"id":900000014,"name":"Made-up Severance","type":"Trap Card","frame":"trap","race":"Counter","tcg":"2009-02-01","ocg":"2008-02-01","formats":["TCG","OCG"]},
{"id":900000015,"name":"Made-up Hollow Token","type":"Token","frame":"token","race":"Fiend","attr":"DARK","atk":0,"def":0,"level":1,"archetype":"Made-up Hollow"},
{"id":900000016,"name":"Made-up Skill","type":"Skill Card","frame":"skill","race":"Made-up Duelist"},
{"id":900000017,"name":"Made-up Coming Tide","type":"Effect Monster","frame":"effect","race":"Aqua","attr":"WATER","atk":1500,"def":1500,"level":4,"ocg":"2026-08-01","formats":["OCG"],"absent":["TCG"],"points":0},
{"id":900000018,"name":"Made-up Nearly Here","type":"Effect Monster","frame":"effect","race":"Aqua","attr":"WATER","atk":1500,"def":1400,"level":4,"tcg":"2026-12-20","ocg":"2026-06-01","formats":["TCG","OCG"]},
{"id":900000019,"name":"Made-up Relic","type":"Spell Card","frame":"spell","race":"Normal"},
{"id":900000020,"name":"Made-up Speaker","type":"Link Effect Monster","frame":"link","race":"Cyberse","attr":"DARK","atk":2300,"link":4,"alts":[900000020,900000120],"tcg":"2018-06-01","ocg":"2018-03-01","formats":["TCG","OCG"],"points":20},
{"id":900000021,"name":"Made-up Twin","type":"Effect Monster","frame":"effect","race":"Warrior","attr":"LIGHT","atk":1600,"def":1000,"level":4,"tcg":"2010-01-01","ocg":"2009-01-01","formats":["TCG","OCG"]},
{"id":900000022,"name":"Made-up Twin","type":"Effect Monster","frame":"effect","race":"Warrior","attr":"LIGHT","atk":1600,"def":1000,"level":4,"tcg":"2010-01-01","ocg":"2009-01-01","formats":["TCG","OCG"]},
{"id":900000023,"name":"Made-up twin","type":"Effect Monster","frame":"effect","race":"Warrior","attr":"LIGHT","atk":1700,"def":1000,"level":4,"tcg":"2010-02-01","ocg":"2009-02-01","formats":["TCG","OCG"]},
{"id":900000024,"name":"Made-up \ue000 Mark","type":"Effect Monster","frame":"effect","race":"Fairy","attr":"LIGHT","atk":800,"def":2000,"level":3,"tcg":"2023-01-01","ocg":"2022-09-01","formats":["TCG","OCG"]},
{"id":900000025,"name":"Made-up \ud83d\ude00 Star","type":"Effect Monster","frame":"effect","race":"Fairy","attr":"LIGHT","atk":800,"def":2000,"level":3,"tcg":"2023-01-01","ocg":"2022-09-01","formats":["TCG","OCG"]},
{"id":900000026,"name":"Made-up Abyss","type":"Effect Monster","frame":"effect","race":"Fiend","attr":"DARK","atk":1,"def":1,"level":-2147483648},
{"id":900000027,"name":"Made-up Shadow","type":"Effect Monster","frame":"effect","race":"Fiend","level":-1},
{"id":900000028,"name":"Made-up Nameless","type":"Effect Monster","frame":"effect","attr":"EARTH","atk":-1,"def":0},
{"id":900000029,"name":"Made-up Zero","type":"Effect Monster","frame":"effect","race":"Fiend","attr":"DARK","atk":0,"def":0,"level":0},
{"id":900000030,"name":"Made-up \u00c9lan","type":"Effect Monster","frame":"effect","race":"Dragon","attr":"LIGHT","atk":2100,"def":1700,"level":6,"archetype":"Made-up Ash","tcg":"2022-01-01","ocg":"2021-09-01","formats":["TCG","OCG"]},
{"id":900000031,"name":"Made-up \u039f\u0394\u039f\u03a3","type":"Quick-Play Spell Card","frame":"spell","race":"Quick-Play","tcg":"2022-02-01","ocg":"2021-10-01","formats":["TCG","OCG"]},
{"id":900000032,"name":"  Made-up Padded\u001c","type":"Trap Card","frame":"trap","race":"Normal","tcgBan":"LIMITED","tcg":"2022-03-01","ocg":"2021-11-01","formats":["TCG","OCG"]}
]"#;

fn field<'a>(input: &'a Value, key: &str) -> &'a Value {
    input.get(key).unwrap_or_else(|| panic!("the input has no {key:?}: {input}"))
}

fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    field(input, key).as_str().unwrap_or_else(|| panic!("{key:?} is not text: {input}"))
}

fn int_of(value: &Value) -> i32 {
    value.as_i64().and_then(|n| i32::try_from(n).ok()).unwrap_or_else(|| panic!("{value} is not an Int"))
}

fn int(input: &Value, key: &str) -> i32 {
    int_of(field(input, key))
}

fn count(input: &Value, key: &str) -> usize {
    usize::try_from(int(input, key)).unwrap_or_else(|_| panic!("{key:?} is not a count: {input}"))
}

/// A key that may be left out or null.
fn given<'a>(input: &'a Value, key: &str) -> Option<&'a Value> {
    input.get(key).filter(|value| !value.is_null())
}

fn opt_text(input: &Value, key: &str) -> Option<String> {
    given(input, key).map(|value| value.as_str().unwrap_or_else(|| panic!("{key:?} is not text: {input}")).to_string())
}

fn opt_int(input: &Value, key: &str) -> Option<i32> {
    given(input, key).map(int_of)
}

fn list<'a>(input: &'a Value, key: &str) -> &'a [Value] {
    given(input, key).map_or(&[], |value| value.as_array().unwrap_or_else(|| panic!("{key:?} is not a list: {input}")))
}

fn text_of(value: &Value) -> String {
    value.as_str().unwrap_or_else(|| panic!("{value} is not text")).to_string()
}

fn texts(input: &Value, key: &str) -> Vec<String> {
    list(input, key).iter().map(text_of).collect()
}

fn ints(input: &Value, key: &str) -> Vec<i32> {
    list(input, key).iter().map(int_of).collect()
}

/// `[a, b]` pairs of text, as `ParityDeck.pairs` writes them.
fn text_pairs(input: &Value, key: &str) -> Vec<(String, String)> {
    list(input, key)
        .iter()
        .map(|pair| {
            let both = pair.as_array().unwrap_or_else(|| panic!("{pair} is not a pair"));
            (text_of(&both[0]), text_of(&both[1]))
        })
        .collect()
}

/// The answer to a sweep: how many lines, and the SHA-256 of them a line end apart.
fn digest(lines: &[String]) -> Value {
    json!({ "lines": lines.len(), "sha256": sha256_hex(lines.join("\n").as_bytes()) })
}

// -------------------------------------------------------------------------------------------------------------
// The pool, decks as text, sections, lists and rules by name.
// -------------------------------------------------------------------------------------------------------------

/// A card of the pool's JSON: `ParityDeck.cardOf`.
pub fn card_of(o: &Value) -> Card {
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

/// The pool, read once: data the cases share, never an answer kept between them.
static PROGRAM_POOL: LazyLock<Vec<Card>> = LazyLock::new(|| {
    let read: Value = serde_json::from_str(POOL).expect("the pool is JSON");
    read.as_array().expect("the pool is a list").iter().map(card_of).collect()
});

/// Every printing to its card's place in the pool, as `ParityDeck.byId` reads it.
static BY_ID: LazyLock<HashMap<i32, usize>> = LazyLock::new(|| {
    let mut out = HashMap::new();
    for (i, card) in PROGRAM_POOL.iter().enumerate() {
        for id in card.passcodes() {
            out.insert(id.0, i);
        }
    }
    out
});

fn pool() -> &'static [Card] {
    &PROGRAM_POOL
}

/// `ParityDeck.lookup`: a printing's card, an alternate artwork read as its card.
fn lookup(id: CardId) -> Option<&'static Card> {
    BY_ID.get(&id.0).and_then(|i| PROGRAM_POOL.get(*i))
}

/// The pool's card for a passcode less [`BASE`].
fn card(n: i32) -> &'static Card {
    lookup(CardId(BASE + n)).unwrap_or_else(|| panic!("no card {n} in the pool"))
}

fn cards_of(input: &Value, key: &str) -> Vec<&'static Card> {
    ints(input, key).into_iter().map(card).collect()
}

/// `ParitySearch.cardLine`, as `ParityDeck.cardLine` writes it: every field read, a tab between, `~` for none.
fn card_line(c: &Card) -> String {
    let num = |n: Option<i32>| n.map_or_else(|| "~".to_string(), |n| n.to_string());
    let words = |w: Option<&String>| w.map_or_else(|| "~".to_string(), Clone::clone);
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
        c.link_markers.join(","),
        num(c.pendulum_scale),
        words(c.archetype.as_ref()),
        c.tcg_ban_status.name().to_string(),
        c.ocg_ban_status.name().to_string(),
        c.alternate_ids.iter().map(|id| id.0.to_string()).collect::<Vec<_>>().join(","),
        words(c.tcg_date.as_ref()),
        words(c.ocg_date.as_ref()),
        c.formats.join(","),
        num(c.genesys_points),
        c.absent_from.iter().cloned().collect::<Vec<_>>().join(","),
    ]
    .join("\t")
}

fn local(id: CardId) -> i32 {
    id.0 - BASE
}

fn ids_of(text: &str) -> Vec<CardId> {
    if text.is_empty() {
        return Vec::new();
    }
    text.split(',').map(|n| CardId(BASE + n.parse::<i32>().unwrap_or_else(|_| panic!("{n:?} is no number")))).collect()
}

/// A deck from its text, `main|extra|side`.
fn deck_of(text: &str) -> Deck {
    let parts: Vec<&str> = text.split('|').collect();
    assert_eq!(parts.len(), 3, "{text:?} is not a deck's three sections");
    Deck { main: ids_of(parts[0]), extra: ids_of(parts[1]), side: ids_of(parts[2]) }
}

fn deck(input: &Value, key: &str) -> Deck {
    deck_of(text(input, key))
}

fn list_text(list: &[CardId]) -> String {
    list.iter().map(|id| local(*id).to_string()).collect::<Vec<_>>().join(",")
}

/// `ParityDeck.deckText`.
fn deck_text(d: &Deck) -> String {
    [list_text(&d.main), list_text(&d.extra), list_text(&d.side)].join("|")
}

fn section_of(name: &str) -> DeckSection {
    DeckSection::ENTRIES.into_iter().find(|s| s.name() == name).unwrap_or_else(|| panic!("no section {name:?}"))
}

fn sections(input: &Value, key: &str) -> Vec<DeckSection> {
    texts(input, key).iter().map(|name| section_of(name)).collect()
}

fn format_of(name: &str) -> Format {
    match name {
        "TCG" => Format::Tcg,
        "OCG" => Format::Ocg,
        other => panic!("no format {other:?}"),
    }
}

/// `ParityDeck.listed`: the Sprite Forbidden, the Pot Limited, the Herald Semi-Limited, the rest Unlimited.
struct Listed;

impl BanSource for Listed {
    fn status_of(&self, card: &Card) -> BanStatus {
        match card.id.0 - BASE {
            1 => BanStatus::Forbidden,
            11 => BanStatus::Limited,
            10 => BanStatus::SemiLimited,
            _ => BanStatus::Unlimited,
        }
    }

    fn label(&self) -> Option<&str> {
        Some("Made-up Lists (TCG)")
    }
}

/// A list by its name: `pool` is none given.
fn limits(name: &str) -> Option<Box<dyn BanSource>> {
    match name {
        "pool" => None,
        "none" => Some(Box::new(NoList)),
        "listed" => Some(Box::new(Listed)),
        "current OCG" => Some(Box::new(Current(Format::Ocg))),
        other => panic!("no list {other:?}"),
    }
}

/// A format and a list, as a sweep names them.
fn rules_of(pairs: &[(String, String)]) -> Vec<(Format, Option<Box<dyn BanSource>>)> {
    pairs.iter().map(|(f, l)| (format_of(f), limits(l))).collect()
}

fn rules(name: &str) -> DeckRules {
    match name {
        "TCG" => DeckRules::default(),
        "OCG" => DeckRules { format: Format::Ocg, ..DeckRules::default() },
        "TCG then" => DeckRules { as_of: Some("2019-06-01".to_string()), ..DeckRules::default() },
        "listed" => DeckRules {
            as_of: Some("2021-01-01".to_string()),
            limits: Some(Box::new(Listed)),
            list_name: Some("Made-up Lists (TCG)".to_string()),
            ..DeckRules::default()
        },
        "Genesys" => DeckRules { genesys_cap: Some(100), ..DeckRules::default() },
        "Genesys OCG" => DeckRules { format: Format::Ocg, genesys_cap: Some(100), ..DeckRules::default() },
        "Genesys small" => {
            DeckRules { genesys_cap: Some(10), as_of: Some("2024-01-01".to_string()), ..DeckRules::default() }
        }
        other => panic!("no rules {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// deck-editor
// -------------------------------------------------------------------------------------------------------------

/// `ParityDeck.editLine`.
fn edit_line(edit: &DeckEdit) -> String {
    match edit {
        DeckEdit::Applied(d) => format!("ok {}", deck_text(d)),
        DeckEdit::Rejected(reason, card) => {
            format!(
                "no {} {}",
                reason.name(),
                card.as_ref().map_or_else(|| "-".to_string(), |c| local(c.id).to_string())
            )
        }
    }
}

/// `ParityDeck.editJson`.
fn edit_json(edit: &DeckEdit) -> Value {
    match edit {
        DeckEdit::Applied(d) => json!({ "applied": deck_text(d) }),
        DeckEdit::Rejected(reason, card) => {
            json!({ "rejected": reason.name(), "card": card.as_ref().map(|c| local(c.id)) })
        }
    }
}

/// A section's positions, as the input lists them under `key`.
fn spots(input: &Value, key: &str, section: DeckSection) -> Vec<i32> {
    ints(field(input, key), section.name())
}

/// A card moved within its own section, as Kotlin says it: done, though the card is not there (improvement 91). Ours says that it is not.
fn moved_as_kotlin(d: &Deck, card: &Card, from: DeckSection, to: DeckSection) -> DeckEdit {
    match deck_editor::move_copy(d, card, from, to) {
        DeckEdit::Rejected(RejectionReason::NotPresent, None) if from == to => DeckEdit::Applied(d.clone()),
        ours => ours,
    }
}

/// One named edit, answered whole.
fn one_edit(input: &Value) -> DeckEdit {
    let d = deck(input, "deck");
    let id = |key: &str| CardId(BASE + int(input, key));
    match text(input, "edit") {
        "add" => {
            let c = card(int(input, "card"));
            let section = match text(input, "section") {
                "default" => c.required_section(),
                name => section_of(name),
            };
            deck_editor::add(&d, c, section, Format::Tcg, None)
        }
        "addAt" => deck_editor::add_at(
            &d,
            card(int(input, "card")),
            section_of(text(input, "section")),
            int(input, "index"),
            Format::Tcg,
            None,
        ),
        "remove" => deck_editor::remove(&d, id("id"), section_of(text(input, "section"))),
        "move" => moved_as_kotlin(
            &d,
            card(int(input, "card")),
            section_of(text(input, "from")),
            section_of(text(input, "to")),
        ),
        "reorderTo" => {
            deck_editor::reorder_to(&d, section_of(text(input, "section")), int(input, "from"), int(input, "before"))
        }
        "moveAt" => deck_editor::move_at(
            &d,
            card(int(input, "card")),
            section_of(text(input, "from")),
            int(input, "fromIndex"),
            section_of(text(input, "to")),
            int(input, "before"),
        ),
        "setCount" => deck_editor::set_count(
            &d,
            card(int(input, "card")),
            section_of(text(input, "section")),
            int(input, "count"),
            Format::Tcg,
            None,
        ),
        "removeAll" => deck_editor::remove_all(&d, id("id")),
        other => panic!("no edit {other:?}"),
    }
}

/// Each sweep of `ParityDeck.editSweeps`, its loops in the exporter's order.
fn edit_sweep(op: &str, input: &Value) -> Vec<String> {
    let d = deck(input, "deck");
    let mut lines = Vec::new();
    match op {
        "add" => {
            for c in cards_of(input, "cards") {
                for s in texts(input, "sections") {
                    for (format, limits) in rules_of(&text_pairs(input, "rules")) {
                        let section = if s == "default" { c.required_section() } else { section_of(&s) };
                        lines.push(edit_line(&deck_editor::add(&d, c, section, format, limits.as_deref())));
                    }
                }
            }
        }
        "addAt" => {
            for c in cards_of(input, "cards") {
                for s in sections(input, "sections") {
                    for i in spots(input, "indices", s) {
                        for (format, limits) in rules_of(&text_pairs(input, "rules")) {
                            lines.push(edit_line(&deck_editor::add_at(&d, c, s, i, format, limits.as_deref())));
                        }
                    }
                }
            }
        }
        "remove" => {
            for n in ints(input, "ids") {
                for s in sections(input, "sections") {
                    lines.push(edit_line(&deck_editor::remove(&d, CardId(BASE + n), s)));
                }
            }
        }
        "removeAt" => {
            for s in sections(input, "sections") {
                for i in spots(input, "indices", s) {
                    lines.push(edit_line(&deck_editor::remove_at(&d, s, i)));
                }
            }
        }
        "move" => {
            for c in cards_of(input, "cards") {
                for from in sections(input, "sections") {
                    for to in sections(input, "sections") {
                        lines.push(edit_line(&moved_as_kotlin(&d, c, from, to)));
                    }
                }
            }
        }
        "reorder" | "reorderTo" => {
            for s in sections(input, "sections") {
                for from in spots(input, "indices", s) {
                    for to in spots(input, "indices", s) {
                        let edit = if op == "reorder" {
                            deck_editor::reorder(&d, s, from, to)
                        } else {
                            deck_editor::reorder_to(&d, s, from, to)
                        };
                        lines.push(edit_line(&edit));
                    }
                }
            }
        }
        "moveAt" => {
            for c in cards_of(input, "cards") {
                for from in sections(input, "sections") {
                    for from_index in spots(input, "from", from) {
                        for to in sections(input, "sections") {
                            for before in spots(input, "indices", to) {
                                lines.push(edit_line(&deck_editor::move_at(&d, c, from, from_index, to, before)));
                            }
                        }
                    }
                }
            }
        }
        "setCount" => {
            for c in cards_of(input, "cards") {
                for s in sections(input, "sections") {
                    for n in ints(input, "counts") {
                        for (format, limits) in rules_of(&text_pairs(input, "rules")) {
                            lines.push(edit_line(&deck_editor::set_count(&d, c, s, n, format, limits.as_deref())));
                        }
                    }
                }
            }
        }
        "removeAll" => {
            for n in ints(input, "ids") {
                lines.push(edit_line(&deck_editor::remove_all(&d, CardId(BASE + n))));
            }
        }
        "remaining" => {
            for c in cards_of(input, "cards") {
                for (format, limits) in rules_of(&text_pairs(input, "rules")) {
                    lines.push(deck_editor::remaining_copies(&d, c, format, limits.as_deref()).to_string());
                }
            }
        }
        other => panic!("no sweep {other:?}"),
    }
    lines
}

/// `deck-editor`: the pool, each card's limits, named edits, and every edit swept over five decks.
pub fn deck_editor(input: &Value) -> Value {
    match text(input, "op") {
        "pool" => json!({
            "cards": pool().len(),
            "sha256": sha256_hex(pool().iter().map(card_line).collect::<Vec<_>>().join("\n").as_bytes()),
        }),
        "limits" => {
            let mut lines = Vec::new();
            for c in cards_of(input, "cards") {
                for (format, limits) in rules_of(&text_pairs(input, "rules")) {
                    let accepts: Vec<String> = DeckSection::ENTRIES
                        .into_iter()
                        .map(|s| deck_validator::section_accepts(c, s).to_string())
                        .collect();
                    lines.push(format!(
                        "{} {} {}",
                        deck_validator::copy_limit(c, format, limits.as_deref()),
                        deck_editor::is_forbidden(c, format, limits.as_deref()),
                        accepts.join(" ")
                    ));
                }
            }
            digest(&lines)
        }
        "edit" => edit_json(&one_edit(input)),
        op => digest(&edit_sweep(op, input)),
    }
}

// -------------------------------------------------------------------------------------------------------------
// deck-history
// -------------------------------------------------------------------------------------------------------------

fn names(id: CardId) -> Option<String> {
    lookup(id).map(|c| c.name.clone())
}

/// `ParityDeck.described`: `describe` by its three flags, the deck opened first.
fn described(before: &Deck, after: &Deck) -> [String; 5] {
    [
        deck_history::describe(before, after, false, true, false, names),
        deck_history::describe(before, after, false, false, false, names),
        deck_history::describe(before, after, true, false, false, names),
        deck_history::describe(before, after, false, false, true, names),
        deck_history::describe(before, after, true, false, true, names),
    ]
}

/// `before>after` pairs, as the sweeps write them.
fn split_pair(pair: &str) -> (&str, &str) {
    pair.split_once('>').unwrap_or_else(|| panic!("{pair:?} is not a pair"))
}

fn deck_pairs(input: &Value) -> Vec<(Deck, Deck)> {
    texts(input, "pairs")
        .iter()
        .map(|pair| {
            let (a, b) = split_pair(pair);
            (deck_of(a), deck_of(b))
        })
        .collect()
}

fn combos_of(input: &Value) -> Vec<Combo> {
    list(input, "combos")
        .iter()
        .map(|c| Combo { name: text(c, "name").to_string(), needs: texts(c, "needs"), steps: texts(c, "steps") })
        .collect()
}

fn plays_of(input: &Value) -> Vec<Play> {
    list(input, "plays")
        .iter()
        .map(|p| Play {
            title: text(p, "title").to_string(),
            cards: texts(p, "cards"),
            needs: texts(p, "needs"),
            step_cards: texts(p, "steps"),
        })
        .collect()
}

fn starters_of(input: &Value) -> Vec<StarterRow> {
    list(input, "starters").iter().map(|r| StarterRow { cards: ints(r, "cards"), ends: texts(r, "ends") }).collect()
}

/// `ParityDeck.ofJson`.
fn of_json(d: &Of) -> Value {
    json!({
        "card": local(d.card.id),
        "combos": d.combos,
        "plays": d.plays,
        "boards": d.boards,
        "any": d.any(),
        "words": deck_dependents::words(d),
    })
}

fn uses_json(input: &Value, gone: &[Card]) -> Value {
    // Kotlin looks at no other names, so none are given.
    let longer = deck_dependents::longer_names(gone, []);
    let used = deck_dependents::of(gone, &longer, &combos_of(input), &plays_of(input), &starters_of(input));
    json!({
        "used": used.iter().map(of_json).collect::<Vec<_>>(),
        "report": deck_dependents::report(&used),
    })
}

/// `deck-history`: each step in words, where adds landed, the counts' line, the stacks and what a cut breaks.
pub fn deck_history(input: &Value) -> Value {
    match text(input, "op") {
        "describe" => {
            let said = described(&deck(input, "before"), &deck(input, "after"));
            json!({ "deck": said[0], "plain": said[1], "groups": said[2], "goals": said[3], "both": said[4] })
        }
        "describeAll" => {
            let lines: Vec<String> = deck_pairs(input).iter().map(|(a, b)| described(a, b).join("\t")).collect();
            digest(&lines)
        }
        "addedAt" => {
            let at: Vec<String> = texts(input, "pairs")
                .iter()
                .map(|pair| {
                    let (a, b) = split_pair(pair);
                    deck_history::added_at(&ids_of(a), &ids_of(b)).map_or_else(|| "-".to_string(), |i| i.to_string())
                })
                .collect();
            json!({ "at": at.join(" ") })
        }
        "counts" => {
            let (main, extra, side) = (count(input, "main"), count(input, "extra"), count(input, "side"));
            json!({
                "forms": deck_counts::forms(main, extra, side),
                "spoken": deck_counts::spoken(main, extra, side),
                "dot": deck_counts::DOT,
            })
        }
        "deckCounts" => {
            let d = deck(input, "deck");
            json!({ "forms": deck_counts::forms_of(&d), "spoken": deck_counts::spoken_of(&d) })
        }
        "stacks" => {
            let stacks = deck_grouping::stacks(&ids_of(text(input, "ids")));
            json!({ "stacks": stacks.iter().map(|s| json!([local(s.id), s.count, s.first_index])).collect::<Vec<_>>() })
        }
        "dependents" => {
            let gone = deck_dependents::last_copies_gone(&deck(input, "before"), &deck(input, "after"), lookup);
            let mut out = uses_json(input, &gone);
            out["gone"] = json!(gone.iter().map(|c| local(c.id)).collect::<Vec<_>>());
            out
        }
        "uses" => {
            let gone: Vec<Card> = cards_of(input, "cards").into_iter().cloned().collect();
            let mut out = uses_json(input, &gone);
            let unused = Of { card: card(10).clone(), combos: Vec::new(), plays: Vec::new(), boards: 0 };
            out["unused"] = json!(deck_dependents::words(&unused));
            out
        }
        "goneAll" => {
            let lines: Vec<String> = deck_pairs(input)
                .iter()
                .map(|(a, b)| {
                    let gone = deck_dependents::last_copies_gone(a, b, lookup);
                    list_text(&gone.iter().map(|c| c.id).collect::<Vec<_>>())
                })
                .collect();
            digest(&lines)
        }
        other => panic!("no op {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// deck-sort
// -------------------------------------------------------------------------------------------------------------

/// A count as `ParityDeck.countsJson` writes it: `[key, n]` pairs in order.
fn counted<K>(counts: &[(K, usize)], key: impl Fn(&K) -> Value) -> Value {
    Value::Array(counts.iter().map(|(k, n)| json!([key(k), n])).collect())
}

/// A double as its bits, sixteen hex digits: `ParityDeck.bits`.
fn bits(x: f64) -> String {
    format!("{:016x}", x.to_bits())
}

/// `deck-sort`: the modes, sections sorted in every mode and format, and sections counted.
pub fn deck_sort(input: &Value) -> Value {
    match text(input, "op") {
        "modes" => json!({
            "modes": SortMode::ENTRIES.iter().map(|m| json!([m.serial_name(), SortMode::display_name(*m)])).collect::<Vec<_>>(),
        }),
        "sort" => {
            let ids = ids_of(text(input, "ids"));
            let mut out = serde_json::Map::new();
            for mode in SortMode::ENTRIES {
                for format in [Format::Tcg, Format::Ocg] {
                    let sorted = deck_sorter::sort(&ids, lookup, *mode, format);
                    out.insert(format!("{} {}", mode.serial_name(), format.name()), Value::from(list_text(&sorted)));
                }
            }
            Value::Object(out)
        }
        "statistics" => {
            let d = deck(input, "deck");
            let Some(section) = opt_text(input, "section") else {
                return json!({ "size": DeckStatistics::of(&d, lookup, DeckSection::Main).section_size });
            };
            let stats = DeckStatistics::of(&d, lookup, section_of(&section));
            let mut odds = Vec::new();
            for copies in ints(input, "copies") {
                for hand in ints(input, "hands") {
                    odds.push(bits(stats.opening_hand_odds(copies, hand)));
                }
            }
            json!({
                "monsters": stats.monsters,
                "spells": stats.spells,
                "traps": stats.traps,
                "total": stats.total(),
                "unknown": stats.unknown_cards,
                "size": stats.section_size,
                "attributes": counted(&stats.by_attribute, |a| Value::from(a.name())),
                "levels": counted(&stats.by_level, |l| Value::from(*l)),
                "races": counted(&stats.by_race, |r| Value::from(r.clone())),
                "archetypes": counted(&stats.by_archetype, |a| Value::from(a.clone())),
                "odds": odds.join(" "),
            })
        }
        other => panic!("no op {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// deck-marks
// -------------------------------------------------------------------------------------------------------------

fn severity_of(name: &str) -> IssueSeverity {
    match name {
        "ERROR" => IssueSeverity::Error,
        "WARNING" => IssueSeverity::Warning,
        other => panic!("no severity {other:?}"),
    }
}

/// A validation as the exporter writes its issues.
fn validation_of(issues: &Value) -> DeckValidation {
    let issues = issues.as_array().unwrap_or_else(|| panic!("{issues} is not a list of issues"));
    DeckValidation {
        issues: issues
            .iter()
            .map(|i| DeckIssue {
                severity: severity_of(text(i, "severity")),
                message: text(i, "message").to_string(),
                section: opt_text(i, "section").map(|s| section_of(&s)),
                card: opt_int(i, "card").map(|n| CardId(BASE + n)),
            })
            .collect(),
    }
}

/// Where a card is drawn: outside the deck, then each section.
const MARK_SECTIONS: [Option<DeckSection>; 4] =
    [None, Some(DeckSection::Main), Some(DeckSection::Extra), Some(DeckSection::Side)];

fn section_word(section: Option<DeckSection>) -> &'static str {
    section.map_or("-", DeckSection::name)
}

/// `ParityDeck.failuresJson`.
fn failures_json(f: &CardFailures) -> Value {
    let mut of = Vec::new();
    for c in pool() {
        for s in MARK_SECTIONS {
            if let Some(why) = CardFailures::of(f, c, s) {
                of.push(format!("{} {}: {why}", local(c.id), section_word(s)));
            }
        }
    }
    json!({
        "empty": f.is_empty(),
        "cards": f.cards().into_iter().map(local).collect::<Vec<_>>(),
        "of": of,
    })
}

/// `ParityDeck.markText`.
fn mark_text(m: Option<&CornerMark>) -> String {
    match m {
        None => "-".to_string(),
        Some(CornerMark::Fails(why)) => format!("F {why}"),
        Some(CornerMark::Points(points)) => format!("P {points}"),
        Some(CornerMark::Limit(copies)) => format!("L {copies}"),
    }
}

fn marks_json(marks: &[(String, String)]) -> Value {
    Value::Array(marks.iter().map(|(id, m)| json!([id, m])).collect())
}

/// `deck-marks`: failures from validations and from rules, the corner marks, and the groups' marks.
pub fn deck_marks(input: &Value) -> Value {
    match text(input, "op") {
        "failures" => failures_json(&CardFailures::of_validation(&validation_of(field(input, "issues")), lookup)),
        "equal" => {
            let all: Vec<CardFailures> = list(input, "validations")
                .iter()
                .map(|v| CardFailures::of_validation(&validation_of(v), lookup))
                .collect();
            let equal: Vec<String> =
                all.iter().map(|a| all.iter().map(|b| if a == b { "1" } else { "0" }).collect::<String>()).collect();
            let none: String = all.iter().map(|a| if *a == CardFailures::NONE { "1" } else { "0" }).collect();
            json!({ "equal": equal.join(" "), "none": none })
        }
        "groupMarks" => {
            let groups: Vec<DeckGroup> = list(input, "groups")
                .iter()
                .map(|g| DeckGroup {
                    id: text(g, "id").to_string(),
                    name: text(g, "name").to_string(),
                    color: int(g, "color"),
                    order: int(g, "order"),
                })
                .collect();
            json!({ "marks": marks_json(&group_marks::marks(&groups)) })
        }
        "marks" => {
            let d = deck(input, "deck");
            let failures = CardFailures::of_rules(&rules(text(input, "rules")), &d, lookup, TODAY);
            let failed = failures_json(&failures);
            let marks = CardMarks { rules: rules(text(input, "rules")), failures };
            let mut lines = Vec::new();
            for c in pool() {
                for s in MARK_SECTIONS {
                    let plain = CardMarks::of(&marks, c, s, false);
                    let limited = CardMarks::of(&marks, c, s, true);
                    if plain.is_some() || limited.is_some() {
                        lines.push(format!(
                            "{} {}: {} / {}",
                            local(c.id),
                            section_word(s),
                            mark_text(plain.as_ref()),
                            mark_text(limited.as_ref())
                        ));
                    }
                }
            }
            json!({ "failures": failed, "marks": lines })
        }
        "defaultMarks" => {
            let marks = CardMarks::default();
            let shown: Vec<String> =
                pool().iter().map(|c| mark_text(CardMarks::of(&marks, c, None, false).as_ref())).collect();
            json!({ "marks": shown.join(" ") })
        }
        "mark" => json!({ "marks": texts(input, "names").iter().map(|n| group_marks::mark(n)).collect::<Vec<_>>() }),
        "marksFor" => json!({ "marks": marks_json(&group_marks::marks_for(&text_pairs(input, "entries"))) }),
        "marksForAll" => {
            let lines: Vec<String> = list(input, "lists")
                .iter()
                .map(|names| {
                    let entries: Vec<(String, String)> = names
                        .as_array()
                        .unwrap_or_else(|| panic!("{names} is not a list of names"))
                        .iter()
                        .enumerate()
                        .map(|(i, n)| (format!("g{i}"), text_of(n)))
                        .collect();
                    group_marks::marks_for(&entries)
                        .iter()
                        .map(|(id, m)| format!("{id}={m}"))
                        .collect::<Vec<_>>()
                        .join(";")
                })
                .collect();
            digest(&lines)
        }
        other => panic!("no op {other:?}"),
    }
}
