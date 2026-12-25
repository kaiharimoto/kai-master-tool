//! Wrong ports, each of which its lane must catch.
//!
//! [`crate::controls`] changes Kotlin's answers and requires the comparison to notice. That proves the comparison
//! works; it does not prove a lane asks enough. A lane with no case on U+001C would pass a port that trims with
//! Rust's whitespace. So each lane lists the wrong ports it was written to refuse, each as one replacement in the
//! ported code, and `cargo xtask mutants` builds each one and requires the lane to fail.
//!
//! A lane's author adds its mutants with it: the mistakes a careful port could make and Kotlin's answers would not
//! forgive. One that survives is a missing case in the Kotlin exporter, not a mutant to delete.
//!
//! A case is held by the wrong ports that fail on it. Take the case out and the wrong port survives, which fails the
//! build, so a lane cannot be thinned to its floor without this list saying which mistake is let back in. A case no
//! wrong port hangs on is held by its count alone.

mod ai;
mod ai_outside;
mod ai_reach;
mod ai_servers;
mod ai_tools;
mod anthropic;
mod builder_pieces;
mod card_sets;
mod chessy;
mod coach;
mod course;
mod crash;
mod crew;
mod deck;
mod duel;
mod duel_ai;
mod duel_dice;
mod duel_match;
mod duel_net;
mod duel_search;
mod duel_series;
mod duel_shortcuts;
mod duel_stores;
mod duel_table;
mod duel_talk;
mod duel_verbs;
mod duel_words;
mod effects;
mod effects_library;
mod eval;
mod exam;
mod face;
mod field;
mod frame;
mod goldfish;
mod guide;
mod guide_layout;
mod health;
mod input;
mod key_scrub;
mod lab;
mod ladder_book;
mod layout;
mod learn_brain;
mod learn_code;
mod learn_insight;
mod learn_line_check;
mod learn_line_read;
mod learn_merges;
mod learn_playbook;
mod learn_predict;
mod learn_proposals;
mod learn_rules;
mod learn_skills;
mod learn_sleep;
mod library;
mod lounge;
mod mapper;
mod material_time;
mod operator;
mod petting;
mod phone;
mod pool;
mod prep;
mod prep_kept;
mod present;
mod present_made;
mod profiles;
mod remote;
mod search;
mod seminar;
mod settings;
mod shootout;
mod shootout_bench;
mod shootout_teach;
mod siding;
mod site;
mod sounds;
mod swarm;
mod swarm_keep;
mod sync;
mod sync_cloud;
mod sync_engine;
mod takes;
mod train;
mod voice;
mod world_avatar;
mod world_desk;
mod world_pages;
mod world_study;
mod zen;

/// Every set of wrong ports: R0 to R2's list in this file, and from R3 on one file a stage's area keeps under
/// `mutants/`, so work on two areas at once adds to two files.
pub const SETS: &[&[Mutant]] = &[
    MUTANTS,
    builder_pieces::MUTANTS,
    input::MUTANTS,
    layout::MUTANTS,
    library::MUTANTS,
    pool::MUTANTS,
    search::MUTANTS,
    deck::MUTANTS,
    duel::MUTANTS,
    shootout::MUTANTS,
    effects_library::MUTANTS,
    goldfish::MUTANTS,
    shootout_bench::MUTANTS,
    shootout_teach::MUTANTS,
    field::MUTANTS,
    siding::MUTANTS,
    effects::MUTANTS,
    duel_ai::MUTANTS,
    coach::MUTANTS,
    duel_match::MUTANTS,
    duel_net::MUTANTS,
    duel_series::MUTANTS,
    ladder_book::MUTANTS,
    duel_search::MUTANTS,
    lounge::MUTANTS,
    mapper::MUTANTS,
    ai::MUTANTS,
    ai_tools::MUTANTS,
    crash::MUTANTS,
    key_scrub::MUTANTS,
    course::MUTANTS,
    crew::MUTANTS,
    exam::MUTANTS,
    guide::MUTANTS,
    lab::MUTANTS,
    seminar::MUTANTS,
    voice::MUTANTS,
    guide_layout::MUTANTS,
    phone::MUTANTS,
    duel_words::MUTANTS,
    duel_table::MUTANTS,
    duel_dice::MUTANTS,
    duel_talk::MUTANTS,
    duel_verbs::MUTANTS,
    duel_shortcuts::MUTANTS,
    learn_playbook::MUTANTS,
    learn_predict::MUTANTS,
    learn_proposals::MUTANTS,
    learn_sleep::MUTANTS,
    learn_insight::MUTANTS,
    learn_brain::MUTANTS,
    learn_code::MUTANTS,
    learn_line_read::MUTANTS,
    learn_line_check::MUTANTS,
    learn_merges::MUTANTS,
    learn_skills::MUTANTS,
    learn_rules::MUTANTS,
    present::MUTANTS,
    present_made::MUTANTS,
    profiles::MUTANTS,
    takes::MUTANTS,
    frame::MUTANTS,
    prep::MUTANTS,
    swarm::MUTANTS,
    swarm_keep::MUTANTS,
    remote::MUTANTS,
    prep_kept::MUTANTS,
    ai_outside::MUTANTS,
    operator::MUTANTS,
    health::MUTANTS,
    ai_servers::MUTANTS,
    eval::MUTANTS,
    ai_reach::MUTANTS,
    anthropic::MUTANTS,
    world_desk::MUTANTS,
    world_pages::MUTANTS,
    world_study::MUTANTS,
    world_avatar::MUTANTS,
    settings::MUTANTS,
    sync::MUTANTS,
    sync_engine::MUTANTS,
    sync_cloud::MUTANTS,
    site::MUTANTS,
    train::MUTANTS,
    duel_stores::MUTANTS,
    zen::MUTANTS,
    card_sets::MUTANTS,
    material_time::MUTANTS,
    face::MUTANTS,
    chessy::MUTANTS,
    petting::MUTANTS,
    sounds::MUTANTS,
];

/// Every wrong port, set after set.
pub fn all() -> impl Iterator<Item = &'static Mutant> {
    SETS.iter().flat_map(|set| set.iter())
}

/// One wrong port: a piece of the ported code, and what it is changed to.
#[derive(Debug, Clone, Copy)]
pub struct Mutant {
    /// The lane that must fail.
    pub lane: &'static str,
    /// The file, from `rust/`.
    pub file: &'static str,
    /// The text as it is. It must be there exactly once.
    pub from: &'static str,
    /// The text it becomes.
    pub to: &'static str,
    /// The mistake, in words.
    pub what: &'static str,
}

const KOTLIN: &str = "crates/neue-core/src/kotlin.rs";
const BASE45: &str = "crates/neue-core/src/ydk/base45.rs";
const HAND: &str = "crates/neue-core/src/hand/mod.rs";
const VERSION: &str = "crates/neue-core/src/update/app_version.rs";
const SHA256: &str = "crates/neue-core/src/sync/sha256.rs";
const JSON: &str = "crates/neue-core/src/json.rs";
const CARD: &str = "crates/neue-core/src/model/card.rs";
const YDK: &str = "crates/neue-core/src/ydk/ydk_codec.rs";
const EXPORTS: &str = "crates/neue-core/src/ydk/deck_exports.rs";
const DECK_FILE: &str = "crates/neue-core/src/ydk/deck_file.rs";
const DTO: &str = "crates/neue-core/src/remote/card_dto.rs";
const GROUPS: &str = "crates/neue-core/src/deck/deck_groups_codec.rs";
const DECK_GROUPS: &str = "crates/neue-core/src/deck/deck_groups.rs";
const IDENTITY: &str = "crates/neue-core/src/model/card_identity.rs";
const LEGALITY: &str = "crates/neue-core/src/deck/legality.rs";
const WEB: &str = "crates/neue-core/src/web/web_codec.rs";
const SIDING: &str = "crates/neue-core/src/siding/deck_siding.rs";
const QR: &str = "crates/neue-core/src/ydk/deck_qr.rs";
const VALIDATOR: &str = "crates/neue-core/src/deck/deck_validator.rs";
const RULES: &str = "crates/neue-core/src/deck/deck_rules.rs";
const GENESYS: &str = "crates/neue-core/src/deck/genesys_rules.rs";
const TABLES: &str = "crates/neue-core/src/kotlin/tables.rs";
const MATCHING: &str = "crates/neue-core/src/search/text_matching.rs";
const HTML: &str = "crates/neue-core/src/ai/web/html_text.rs";
const BANLISTS: &str = "crates/neue-core/src/cards/banlists.rs";
const WIKITEXT: &str = "crates/neue-core/src/cards/wikitext.rs";
const BAN_WORDS: &str = "crates/neue-core/src/cards/banlist_words.rs";
const DECK: &str = "crates/neue-core/src/model/deck.rs";
const KOTLINX: &str = "crates/neue-core/src/kotlinx.rs";
const BAN_STORE: &str = "crates/neue-core/src/cards/banlist_store.rs";
const REGIONS: &str = "crates/neue-core/src/cards/region_check.rs";
const YUGIPEDIA: &str = "crates/neue-core/src/ai/rules/yugipedia.rs";
const MAPPER: &str = "crates/neue-core/src/data/card_mapper.rs";
const STORE_DECKS: &str = "crates/neue-store/src/decks.rs";
const STORE_CARDS: &str = "crates/neue-store/src/cards.rs";
const SCHEMA: &str = "crates/neue-store/src/schema.rs";
const GENERATED: &str = "crates/neue-core/src/stored/generated.rs";
const SANITISE: &str = "crates/neue-core/src/stored/sanitise.rs";
const DOCUMENTS: &str = "crates/neue-core/src/stored/documents.rs";
const PATHS: &str = "crates/neue-core/src/backup/paths.rs";
const BACKUP: &str = "crates/neue-core/src/backup/mod.rs";
const STORE_BACKUP: &str = "crates/neue-store/src/backup.rs";

/// R0 to R2's wrong ports.
pub const MUTANTS: &[Mutant] = &[
    // R1: whether a deck is legal under the rules in force.
    Mutant {
        lane: "deck-rules",
        file: VALIDATOR,
        from: "let label = if limit == 0 { \"is Forbidden\".to_string() } else { format!(\"is limited to {limit}\") };",
        to: "let label = format!(\"is limited to {limit}\");",
        what: "a Forbidden card said to be limited to none",
    },
    Mutant {
        lane: "deck-rules",
        file: VALIDATOR,
        from: "let on = limits.and_then(BanSource::label).map(|l| format!(\" on the {l}\")).unwrap_or_default();",
        to: "let on = String::new();",
        what: "a dated list's name left out of the words",
    },
    Mutant {
        lane: "deck-rules",
        file: VALIDATOR,
        from: "        if seen.contains(&card.id) {\n            continue;\n        }",
        to: "",
        what: "a card's printings checked once each, so its copies are said twice",
    },
    Mutant {
        lane: "deck-rules",
        file: VALIDATOR,
        from: "        DeckSection::Extra => card.is_extra_deck(),",
        to: "        DeckSection::Extra => true,",
        what: "a Main Deck card let into the Extra Deck",
    },
    Mutant {
        lane: "deck-rules",
        file: VALIDATOR,
        from: "    if deck.main.len() > 40 {",
        to: "    if deck.main.len() >= 40 {",
        what: "a forty-card Main Deck warned about",
    },
    Mutant {
        lane: "deck-rules",
        file: GENESYS,
        from: "        b.total().cmp(&a.total()).then(b.each.cmp(&a.each))",
        to: "        a.total().cmp(&b.total()).then(b.each.cmp(&a.each))",
        what: "the cheapest card first",
    },
    Mutant {
        lane: "deck-rules",
        file: GENESYS,
        from: "        if !distinct_unknown.contains(&id) {\n            distinct_unknown.push(id);\n        }",
        to: "        distinct_unknown.push(id);",
        what: "an unknown card's copies each listed",
    },
    Mutant {
        lane: "deck-rules",
        file: RULES,
        from: "crate::kotlin::trim(name.split_once(\" Lists\").map_or(name.as_str(), |(before, _)| before))",
        to: "name",
        what: "a dated list named whole in the standing",
    },
    Mutant {
        lane: "deck-rules",
        file: RULES,
        from: "        let mut v = deck_validator::validate(deck, cards, Format::Tcg, Some(day), Some(&NoList));",
        to: "        let mut v = deck_validator::validate(deck, cards, Format::Tcg, Some(day), None);",
        what: "Genesys held to the pool's list",
    },
    // R1: the deck's QR codes.
    Mutant {
        lane: "deck-qr",
        file: QR,
        from: "    for unit in payload.encode_utf16() {\n        h ^= u32::from(unit);",
        to: "    for unit in payload.bytes() {\n        h ^= u32::from(unit);",
        what: "the tag hashed over UTF-8 bytes, not UTF-16 units",
    },
    Mutant {
        lane: "deck-qr",
        file: QR,
        from: "        digits.push(char::from_digit(n % 36, 36).unwrap_or('0').to_ascii_uppercase());",
        to: "        digits.push(char::from_digit(n % 36, 36).unwrap_or('0'));",
        what: "the tag in lower case",
    },
    Mutant {
        lane: "deck-qr",
        file: QR,
        from: "    if !kotlin::is_blank(text.get(..start)?) {\n        return None;\n    }",
        to: "",
        what: "a code read after words before it",
    },
    Mutant {
        lane: "deck-qr",
        file: QR,
        from: "    let payload = text.get(start + PREFIX.len()..)?.trim_end_matches(['\\n', '\\r']);",
        to: "    let payload = text.get(start + PREFIX.len()..)?.trim_end();",
        what: "a code's trailing space trimmed, though a space is a Base45 digit",
    },
    Mutant {
        lane: "deck-qr",
        file: QR,
        from: "let shared: Vec<String> = covers.iter().filter(|c| **c > 0).map(ToString::to_string).collect();",
        to: "let shared: Vec<String> = covers.iter().filter(|c| **c != 0).map(ToString::to_string).collect();",
        what: "an own picture's cover sent in the code",
    },
    Mutant {
        lane: "deck-qr",
        file: QR,
        from: "        if c.is_ascii_lowercase() && chars.get(i + 1).is_some_and(char::is_ascii_uppercase) {",
        to: "        if c.is_ascii_lowercase() && chars.get(i + 1).is_some_and(char::is_ascii_lowercase) {",
        what: "a key's words not parted at its capitals",
    },
    Mutant {
        lane: "deck-qr",
        file: QR,
        from: "        if self.tag.as_deref() != Some(part_tag) || count != self.of {",
        to: "        if self.tag.is_none() {",
        what: "a part of another deck added to the one being collected",
    },
    Mutant {
        lane: "deck-qr",
        file: EXPORTS,
        from: "            if text.as_bytes().get(at) == Some(&b'!') {\n                at += 1;\n            }\n            return text.get(start..at);",
        to: "            if text.as_bytes().get(at) != Some(&b'!') {\n                break;\n            }\n            return text.get(start..at + 1);",
        what: "a ydke code without its last ! not found",
    },
    Mutant {
        lane: "deck-qr",
        file: EXPORTS,
        from: "MARKERS.contains(&kotlin::trim(line).to_lowercase().as_str())",
        to: "MARKERS.contains(&kotlin::trim(line))",
        what: "a section marker in capitals not taken as a deck",
    },
    // R1: siding plans.
    Mutant {
        lane: "siding",
        file: SIDING,
        from: "let n = e.int_or_null().or_else(|| kotlin::to_int_or_null(kotlin::trim(content)))?;",
        to: "let n = e.int_or_null()?;",
        what: "a passcode in another script's digits or with a plus sign dropped",
    },
    Mutant {
        lane: "siding",
        file: SIDING,
        from: "if !covers.contains(&card) && covers.len() < COVERS {",
        to: "if !covers.contains(&card) {",
        what: "every cover kept, not three",
    },
    Mutant {
        lane: "siding",
        file: SIDING,
        from: "            .or_else(|| string(obj, \"ydkDeckName\"))",
        to: "            .or_else(|| string(obj, \"ydkDeckName\").filter(|n| !kotlin::is_blank(n)))",
        what: "a blank legacy ydk name passed over for the key",
    },
    Mutant {
        lane: "siding",
        file: SIDING,
        from: "        if matchups.iter().any(|m| m.id == id) {\n            continue;\n        }",
        to: "",
        what: "two matchups with one id both kept",
    },
    Mutant {
        lane: "siding",
        file: SIDING,
        from: "    if extended.and_then(|e| e.get(KEY)).and_then(Element::as_object).is_none() {\n        return extended.cloned();\n    }",
        to: "",
        what: "a payload with no siding object rewritten by a remap",
    },
    Mutant {
        lane: "siding",
        file: SIDING,
        from: "if is_extra(*card) { (&mut extra, &mut main) } else",
        to: "if is_extra(*card) { (&mut main, &mut extra) } else",
        what: "an Extra Deck card sided out of the Main Deck first",
    },
    Mutant {
        lane: "siding",
        file: SIDING,
        from: "        for pick in picked.iter().filter(|(c, _)| *c == card).flat_map(|(_, p)| p) {",
        to: "        for pick in picked.iter().filter(|(c, _)| *c == card && false).flat_map(|(_, p)| p) {",
        what: "the copies picked ignored",
    },
    Mutant {
        lane: "siding",
        file: SIDING,
        from: "    if !kotlin::is_blank(&p.note) {\n        o.put(\"note\", Element::string(&p.note));",
        to: "    if !p.note.is_empty() {\n        o.put(\"note\", Element::string(&p.note));",
        what: "a plan's note of spaces written",
    },
    // R1: webs of decks.
    Mutant {
        lane: "webs",
        file: WEB,
        from: "    for line in kotlin::lines(text.strip_prefix('\\u{feff}').unwrap_or(text)) {",
        to: "    for line in kotlin::split(text.strip_prefix('\\u{feff}').unwrap_or(text), '\\n') {",
        what: "a web split at line feeds only, so a file with carriage returns is one line",
    },
    Mutant {
        lane: "webs",
        file: JSON,
        from: "            if self.quoted_keys && !quoted {",
        to: "            if self.quoted_keys && quoted && !quoted {",
        what: "a header with unquoted keys read",
    },
    Mutant {
        lane: "webs",
        file: WEB,
        from: "    let rounded = percent.round_ties_even();",
        to: "    let rounded = percent.round();",
        what: "a share half way rounded up, not to even",
    },
    Mutant {
        lane: "webs",
        file: WEB,
        from: "    kotlin::trim_start(text.strip_prefix('\\u{feff}').unwrap_or(text)).starts_with(MAGIC)",
        to: "    text.strip_prefix('\\u{feff}').unwrap_or(text).trim_start().starts_with(MAGIC)",
        what: "the space before #ydkw trimmed by Rust's rules",
    },
    Mutant {
        lane: "webs",
        file: WEB,
        from: "one_line(&deck.id).replace(' ', \"-\")",
        to: "one_line(&deck.id)",
        what: "a deck id with a space written as it is",
    },
    Mutant {
        lane: "webs",
        file: WEB,
        from: "let placed = head.decks.iter().rev().find(|d| d.id == id);",
        to: "let placed = head.decks.iter().find(|d| d.id == id);",
        what: "the first of two header entries for an id taken",
    },
    Mutant {
        lane: "webs",
        file: WEB,
        from: "        if blocks.is_empty()\n            && let Some(rest) = line.strip_prefix(WEB)",
        to: "        if let Some(rest) = line.strip_prefix(WEB)",
        what: "a #web line inside a deck read as the header",
    },
    Mutant {
        lane: "webs",
        file: WEB,
        from: "    let place = |id: &str| head.decks.iter().position(|d| d.id == id).unwrap_or(usize::MAX);",
        to: "    let place = |id: &str| head.decks.iter().position(|d| d.id == id).unwrap_or(0);",
        what: "a deck the header does not list put first",
    },
    // R1: one card whatever its printing, and where and when it is legal.
    Mutant {
        lane: "card-identity",
        file: IDENTITY,
        from: "        let card = canonical(*id, &cards);",
        to: "        let card = *id;",
        what: "copies counted by passcode, not by card",
    },
    Mutant {
        lane: "card-identity",
        file: IDENTITY,
        from: "        None => deck.main.iter().chain(&deck.extra).chain(&deck.side).filter(|each| **each == id).count(),",
        to: "        None => 0,",
        what: "a passcode the pool does not know counted as none",
    },
    Mutant {
        lane: "legality",
        file: LEGALITY,
        from: "        && kotlin::compare(date, as_of).is_gt()",
        to: "        && kotlin::compare(date, as_of).is_ge()",
        what: "a card out on the day asked counted as not yet out",
    },
    Mutant {
        lane: "legality",
        file: LEGALITY,
        from: "    if let (Some(as_of), Some(date)) = (as_of, date)\n        && is_date(date)\n",
        to: "    if let (Some(as_of), Some(date)) = (as_of, date)\n",
        what: "a release date that is no date compared as one",
    },
    Mutant {
        lane: "legality",
        file: LEGALITY,
        from: "        return if card.absent_from.contains(region) { Release::NotReleased(format) } else { Release::Unknown };",
        to: "        return Release::NotReleased(format);",
        what: "a region the pool leaves out taken as not released, with no second source",
    },
    Mutant {
        lane: "legality",
        file: LEGALITY,
        from: "        (Some(month), Some(day)) => format!(\"{day} {month} {year}\"),",
        to: "        (Some(month), Some(_)) => format!(\"{} {month} {year}\", parts[2]),",
        what: "a day written with its leading zero",
    },
    Mutant {
        lane: "legality",
        file: LEGALITY,
        from: "let only = if format == Format::Tcg && card.ocg_date.is_some() { \" (OCG only)\" } else { \"\" };",
        to: "let only = if card.ocg_date.is_some() { \" (OCG only)\" } else { \"\" };",
        what: "OCG only said of a card missing from the OCG",
    },
    // R1: the groups in a .ydkx payload.
    Mutant {
        lane: "deck-groups",
        file: GROUPS,
        from: "        if key != KEY && key != SETS_KEY {",
        to: "        if key != SETS_KEY {",
        what: "the groups key left in its place, not moved after the others",
    },
    Mutant {
        lane: "deck-groups",
        file: JSON,
        from: "        let inner = content.trim_matches([' ', '\\n', '\\r', '\\t']);",
        to: "        let inner = content.as_str();",
        what: "a number with a space round it refused",
    },
    Mutant {
        lane: "deck-groups",
        file: JSON,
        from: concat!("            Self::Null => Some(\"null\"),\n", "            Self::Primitive"),
        to: concat!("            Self::Null => None,\n", "            Self::Primitive"),
        what: "null not counted a primitive, so a null id drops its group",
    },
    Mutant {
        lane: "deck-groups",
        file: GROUPS,
        from: "let (Some(passcode), Some(group)) = (kotlin::to_int_or_null(key), value.content())",
        to: "let (Some(passcode), Some(group)) = (key.parse::<i32>().ok(), value.content())",
        what: "a card's passcode read by Rust's parse",
    },
    Mutant {
        lane: "deck-groups",
        file: GROUPS,
        from: "            && !fitted.contains(&id)\n",
        to: "",
        what: "a card in the Fitted order twice kept twice",
    },
    Mutant {
        lane: "deck-groups",
        file: GROUPS,
        from: "let Some(id) = obj.get(\"id\").and_then(Element::content).filter(|id| !kotlin::is_blank(id)) else { continue };",
        to: "let Some(id) = obj.get(\"id\").and_then(Element::content) else { continue };",
        what: "a set with a blank id kept",
    },
    Mutant {
        lane: "deck-groups",
        file: DECK_GROUPS,
        from: "        out.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| kotlin::compare(&a.id, &b.id)));",
        to: "        out.sort_by(|a, b| a.order.cmp(&b.order));",
        what: "groups of one order left as stored, not by id",
    },
    Mutant {
        lane: "deck-groups",
        file: GROUPS,
        from: "    if !kotlin::is_blank(&goal.condition) {",
        to: "    if !goal.condition.is_empty() {",
        what: "a condition of spaces written",
    },
    Mutant {
        lane: "deck-groups",
        file: GROUPS,
        from: "            if set.id != *current {",
        to: "            if set.id != \"\" {",
        what: "the set in use written with its stale groups",
    },
    Mutant {
        lane: "deck-groups",
        file: GROUPS,
        from: ".filter(|n| !kotlin::is_blank(n)).unwrap_or(id);",
        to: ".unwrap_or(id);",
        what: "a set with a blank name keeps the blank",
    },
    // R1: a card from YGOPRODeck.
    Mutant {
        lane: "cards",
        file: DTO,
        from: "    if kotlin::is_blank(&card.frame_type) {",
        to: "    if card.frame_type.is_empty() {",
        what: "a frame of spaces kept, not taken from the type",
    },
    Mutant {
        lane: "cards",
        file: CARD,
        from: "Self::ENTRIES.into_iter().find(|a| kotlin::equals_ignore_case(a.name(), raw))",
        to: "Self::ENTRIES.into_iter().find(|a| a.name().eq_ignore_ascii_case(raw))",
        what: "an attribute matched ignoring ASCII case only",
    },
    Mutant {
        lane: "cards",
        file: TABLES,
        from: "(0x0130, 0x0069)",
        to: "(0x0130, 0x0130)",
        what: "a dotted capital I kept as it is, as Rust's full mapping does not give one unit",
    },
    Mutant {
        lane: "cards",
        file: DTO,
        from: concat!(
            "        if !card.alternate_ids.contains(&CardId(image.id)) {\n",
            "            card.alternate_ids.push(CardId(image.id));\n",
            "        }"
        ),
        to: "        card.alternate_ids.push(CardId(image.id));",
        what: "an artwork listed twice kept twice",
    },
    Mutant {
        lane: "cards",
        file: DTO,
        from: "        if !format.is_empty() && !card.formats.iter().any(|f| f == format) {",
        to: "        if !format.is_empty() {",
        what: "a region named twice kept twice",
    },
    Mutant {
        lane: "cards",
        file: DTO,
        from: "    let dated = |date: &Option<String>| date.as_ref().filter(|d| !kotlin::is_blank(d)).cloned();",
        to: "    let dated = |date: &Option<String>| date.clone();",
        what: "a blank release date taken as the date",
    },
    Mutant {
        lane: "cards",
        file: DTO,
        from: "            \"type\" if !null => card.type_name = text(value, key)?,",
        to: "            \"type\" => card.type_name = text(value, key)?,",
        what: "a null type refused, not the default",
    },
    Mutant {
        lane: "cards",
        file: DTO,
        from: "    let read = json::parse_stream(text_in)",
        to: "    let read = json::parse(text_in)",
        what: "a key given twice read once, so a bad first one passes",
    },
    Mutant {
        lane: "cards",
        file: DTO,
        from: concat!("        return Err(DecodeError::MissingField(\"id\"));\n", "    }\n", "    Ok(out)"),
        to: concat!("        return Err(wrong(\"no id\"));\n", "    }\n", "    Ok(out)"),
        what: "an artwork with no id the wrong exception",
    },
    Mutant {
        lane: "cards",
        file: JSON,
        from: "        accumulator = to_i64(value).ok_or_else(|| refused(\"past a Long\"))?;",
        to: "        accumulator = 0;",
        what: "a number with an exponent read as zero",
    },
    Mutant {
        lane: "cards",
        file: JSON,
        from: "            '-' | '+' if has_exponent => {",
        to: "            '-' | '+' => {",
        what: "a plus sign taken before the digits",
    },
    // R1: the deck files and codes.
    Mutant {
        lane: "ydk",
        file: CARD,
        from: "!text.encode_utf16().all(kotlin::is_digit)",
        to: "!text.bytes().all(|b| b.is_ascii_digit())",
        what: "a passcode in ASCII digits only",
    },
    Mutant {
        lane: "ydk",
        file: YDK,
        from: "        let line = kotlin::trim(raw);",
        to: "        let line = raw.trim();",
        what: "lines trimmed by Rust's rules, not the JVM's",
    },
    Mutant {
        lane: "ydk",
        file: YDK,
        from: "let text = text.strip_prefix('\\u{feff}').unwrap_or(text);",
        to: "let text = text;",
        what: "a byte-order mark read as part of the first line",
    },
    Mutant {
        lane: "ydk",
        file: YDK,
        from: "            let marker = words.to_lowercase();",
        to: "            let marker = words.to_ascii_lowercase();",
        what: "a marker lowered in ASCII only, which misses the Kelvin sign",
    },
    Mutant {
        lane: "ydk",
        file: YDK,
        from: "let author = words.strip_prefix(\"created by\").unwrap_or(words);",
        to: "let author = marker.strip_prefix(\"created by\").unwrap_or(&marker);",
        what: "the maker's words lowered with the marker",
    },
    Mutant {
        lane: "ydk",
        file: YDK,
        from: "extended = extended_payload(kotlin::trim(&payload), &mut warnings);",
        to: "extended = extended_payload(&payload, &mut warnings);",
        what: "an extended payload of only blank lines warned about",
    },
    Mutant {
        lane: "ydk",
        file: YDK,
        from: "take_units(line, 60)",
        to: "line.chars().take(60).collect::<String>()",
        what: "a skipped line cut at sixty characters, not sixty UTF-16 units",
    },
    Mutant {
        lane: "ydk",
        file: YDK,
        from: "(\"!side\\n\", &deck.side)",
        to: "(\"#side\\n\", &deck.side)",
        what: "the side deck written #side, not YGOPro's !side",
    },
    Mutant {
        lane: "ydk",
        file: YDK,
        from: "created_by.filter(|maker| !kotlin::is_blank(maker))",
        to: "created_by.filter(|maker| !maker.is_empty())",
        what: "a maker of only spaces written",
    },
    Mutant {
        lane: "ydke",
        file: EXPORTS,
        from: "        let padding = group.iter().rev().take_while(|b| **b == b'=').count();",
        to: "        let padding = 0;",
        what: "padding read as a symbol",
    },
    Mutant {
        lane: "ydke",
        file: EXPORTS,
        from: concat!(
            "        if kept.get(take..)?.iter().any(|b| *b != 0) {\n",
            "            return None;\n",
            "        }"
        ),
        to: concat!("        if kept.get(take..).is_none() {\n", "            return None;\n", "        }"),
        what: "bits under the padding left unchecked",
    },
    Mutant {
        lane: "ydke",
        file: EXPORTS,
        from: "    let body = kotlin::trim(code).strip_prefix(YDKE_PREFIX)?;",
        to: "    let body = code.strip_prefix(YDKE_PREFIX)?;",
        what: "a code with spaces round it refused",
    },
    Mutant {
        lane: "ydke",
        file: EXPORTS,
        from: "CardId(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))",
        to: "CardId(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))",
        what: "passcodes read big-endian",
    },
    Mutant {
        lane: "deck-file",
        file: DECK_FILE,
        from: "        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),",
        to: "        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_be_bytes),",
        what: "the marks of the two ways round taken for each other",
    },
    Mutant {
        lane: "deck-file",
        file: DECK_FILE,
        from: "            Some(1) => utf16(bytes, u16::from_le_bytes),",
        to: "            Some(1) => String::from_utf8_lossy(bytes).into_owned(),",
        what: "a file with no mark never read as UTF-16",
    },
    Mutant {
        lane: "deck-file",
        file: DECK_FILE,
        from: "    if second > first && second * 2 >= pairs {",
        to: "    if second > first {",
        what: "one zero in a file taken for UTF-16",
    },
    Mutant {
        lane: "deck-file",
        file: DECK_FILE,
        from: "    if second > first && second * 2 >= pairs {",
        to: "    if second > first && second * 2 > pairs {",
        what: "half of the file in zeros not enough",
    },
    Mutant {
        lane: "deck-file",
        file: DECK_FILE,
        from: "    } else if first > second && first * 2 >= pairs {",
        to: "    } else if first > second && first * 2 > pairs {",
        what: "the same the other way round",
    },
    Mutant {
        lane: "deck-file",
        file: DECK_FILE,
        from: "const LOOKED_AT: usize = 1024;",
        to: "const LOOKED_AT: usize = 1 << 30;",
        what: "the whole of a file looked at for its zeros",
    },
    Mutant {
        lane: "deck-file",
        file: DECK_FILE,
        from: "    if read.document.deck.total_cards() > 0 || read.document.is_ydkx() {",
        to: "    if read.document.deck.total_cards() > 0 {",
        what: "a payload with no cards refused",
    },
    Mutant {
        lane: "deck-file",
        file: DECK_FILE,
        from: "c.unwrap_or(char::REPLACEMENT_CHARACTER)",
        to: "c.unwrap_or(' ')",
        what: "half of a pair made a space",
    },
    Mutant {
        lane: "deck-file",
        file: DECK_FILE,
        from: "        1 => \"holds no cards: its one line could not be read\".to_string(),\n",
        to: "",
        what: "one line counted as several",
    },
    Mutant {
        lane: "deck-text",
        file: EXPORTS,
        from: concat!("        if !lines.is_empty() {\n", "            lines.push(String::new());\n", "        }"),
        to: concat!("        if lines.is_empty() {\n", "            lines.push(String::new());\n", "        }"),
        what: "the blank line between sections put before the first",
    },
    Mutant {
        lane: "deck-text",
        file: EXPORTS,
        from: "                None => counts.push((*id, 1)),",
        to: "                None => counts.insert(0, (*id, 1)),",
        what: "cards listed last seen first",
    },
    // R1: Kotlin's number rules and kotlinx's JSON tree.
    Mutant {
        lane: "kotlin-numbers",
        file: KOTLIN,
        from: concat!(
            "            0x002b => {}\n",
            "            _ => return None,\n",
            "        }\n",
            "        start = 1;",
        ),
        to: concat!(
            "            0x002b if signed => {}\n",
            "            _ => return None,\n",
            "        }\n",
            "        start = 1;",
        ),
        what: "a ULong that refuses a plus sign",
    },
    Mutant {
        lane: "kotlin-numbers",
        file: KOTLIN,
        from: "-> Option<f64> {\n    let text = text.trim_matches(|c: char| c <= ' ');",
        to: "-> Option<f64> {\n    let text = text.trim_matches(' ');",
        what: "only spaces trimmed round a decimal, not the controls",
    },
    Mutant {
        lane: "kotlin-numbers",
        file: KOTLIN,
        from: "-> Option<f32> {\n    let text = text.trim_matches(|c: char| c <= ' ');",
        to: "-> Option<f32> {\n    let text = text.trim_matches(' ');",
        what: "only spaces trimmed round a float, not the controls",
    },
    Mutant {
        lane: "kotlin-numbers",
        file: KOTLIN,
        from: "f64::INFINITY,\n        _ => {\n            let body = body.strip_suffix(['f', 'F', 'd', 'D'])",
        to: "f64::INFINITY,\n        _ => {\n            let body = body.strip_suffix(['f', 'F'])",
        what: "a decimal with a d suffix refused",
    },
    Mutant {
        lane: "kotlin-numbers",
        file: KOTLIN,
        from: "f32::INFINITY,\n        _ => {\n            let body = body.strip_suffix(['f', 'F', 'd', 'D'])",
        to: "f32::INFINITY,\n        _ => {\n            let body = body.strip_suffix(['f', 'F'])",
        what: "a float with a d suffix refused",
    },
    Mutant {
        lane: "kotlin-numbers",
        file: KOTLIN,
        from: "        \"NaN\" => return Some(f32::NAN),",
        to: "        \"NaN\" => f32::NAN,",
        what: "a NaN read with its sign",
    },
    Mutant {
        lane: "kotlin-numbers",
        file: KOTLIN,
        from: "    if (-3..7).contains(&exponent) {",
        to: "    if (-3..=7).contains(&exponent) {",
        what: "ten million printed plainly",
    },
    Mutant {
        lane: "kotlin-numbers",
        file: KOTLIN,
        from: concat!(
            "read.to_bits() == value.abs().to_bits()) {\n",
            "        closest\n",
            "    } else {\n",
            "        shortest\n",
            "    };\n",
            "    java_decimal(value < 0.0, &scientific)\n",
            "}\n\n/// `Float.toString()`"
        ),
        to: concat!(
            "read.to_bits() == value.abs().to_bits()) {\n",
            "        shortest\n",
            "    } else {\n",
            "        shortest\n",
            "    };\n",
            "    java_decimal(value < 0.0, &scientific)\n",
            "}\n\n/// `Float.toString()`"
        ),
        what: "the shortest digits Rust finds, not the closest of that length",
    },
    Mutant {
        lane: "kotlin-numbers",
        file: KOTLIN,
        from: "let up = rest > half || (rest == half && (sticky || mantissa & 1 == 1));",
        to: "let up = rest >= half;",
        what: "a hex float halfway between two doubles rounded up, not to even",
    },
    Mutant {
        lane: "kotlin-numbers",
        file: KOTLIN,
        from: concat!(
            "pub fn to_long_or_null(text: &str) -> Option<i64> {\n",
            "    let (negative, value) = whole(text, true)?;",
        ),
        to: concat!(
            "pub fn to_long_or_null(text: &str) -> Option<i64> {\n",
            "    if let Ok(n) = text.parse::<i64>() {\n",
            "        return Some(n);\n",
            "    }\n",
            "    let (negative, value) = whole(text, true)?;\n",
            "    if text.len() > 0 {\n",
            "        return None;\n",
            "    }",
        ),
        what: "a Long read by Rust's parse, ASCII digits only",
    },
    Mutant {
        lane: "kotlinx-json",
        file: JSON,
        from: "                    if self.stream {\n",
        to: "                    if self.stream || self.at > 0 {\n",
        what: "an array ended at its first bracket",
    },
    Mutant {
        lane: "kotlinx-json",
        file: JSON,
        from: "            self.entries[at].1 = value;\n",
        to: concat!(
            "            self.entries.remove(at);\n",
            "            self.places = None;\n",
            "            self.entries.push((key, value));\n",
        ),
        what: "a key given twice moved to its last place",
    },
    Mutant {
        lane: "kotlinx-json",
        file: JSON,
        from: concat!(
            "    } else if let Some(unsigned) = kotlin::to_ulong_or_null(content) {\n",
            "        out.push_str(&unsigned.to_string());\n",
            "    } else if let Some(double) = kotlin::to_double_or_null(content) {",
        ),
        to: "    } else if let Some(double) = kotlin::to_double_or_null(content) {",
        what: "a number past a Long written as a double, not as a ULong",
    },
    Mutant {
        lane: "kotlinx-json",
        file: JSON,
        from: "format!(\"\\\\u{:04x}\", u32::from(c))",
        to: "format!(\"\\\\u{:04X}\", u32::from(c))",
        what: "control characters escaped in upper-case hex",
    },
    Mutant {
        lane: "kotlinx-json",
        file: JSON,
        from: "Ok(if !quoted && text == \"null\" {",
        to: "Ok(if !quoted && text.eq_ignore_ascii_case(\"null\") {",
        what: "a word read as null whatever its case",
    },
    Mutant {
        lane: "kotlinx-json",
        file: JSON,
        from: concat!(
            "                    if self.peek() == Some('}') {\n",
            "                        return Err(self.fail(\"a comma before the end of an object\"));\n",
            "                    }",
        ),
        to: concat!(
            "                    if self.peek() == Some('}') {\n",
            "                        self.at += 1;\n",
            "                        return Ok(Element::Object(object));\n",
            "                    }",
        ),
        what: "a comma before the end of an object taken",
    },
    Mutant {
        lane: "kotlinx-json",
        file: JSON,
        from: "        '\\0'..='\\u{1f}' => Class::Invalid,",
        to: "        '\\0'..='\\u{1f}' => Class::Other,",
        what: "a control character between tokens read as part of a word",
    },
    Mutant {
        lane: "kotlinx-json",
        file: JSON,
        from: "            '\\0'..='\\u{1f}' => out.push_str(&format!(",
        to: "            '\\0'..='\\u{1f}' | '\\u{7f}' => out.push_str(&format!(",
        what: "delete escaped, which kotlinx writes as it is",
    },
    Mutant {
        lane: "kotlinx-json",
        file: JSON,
        from: "'\"' | '\\\\' => Class::Token",
        to: "'\"' => Class::Token",
        what: "a backslash read as part of an unquoted word",
    },
    Mutant {
        lane: "kotlinx-json",
        file: JSON,
        from: "    } else if content == \"true\" || content == \"false\" {",
        to: "    } else if content.eq_ignore_ascii_case(\"true\") || content.eq_ignore_ascii_case(\"false\") {",
        what: "TRUE written as a boolean",
    },
    // The JVM's characters.
    Mutant {
        lane: "kotlin-chars",
        file: KOTLIN,
        from: "| 0x001c..=0x0020",
        to: "| 0x0020",
        what: "whitespace without the JVM's four separators",
    },
    Mutant {
        lane: "kotlin-chars",
        file: KOTLIN,
        from: "| 0x00a0",
        to: "| 0x00a0 | 0x0085",
        what: "U+0085 counted as whitespace, as Rust counts it",
    },
    Mutant {
        lane: "kotlin-chars",
        file: KOTLIN,
        from: "0xabf0, 0xff10,",
        to: "0xabf0, 0xff11,",
        what: "the fullwidth digits begun one late",
    },
    Mutant {
        lane: "kotlin-chars",
        file: KOTLIN,
        from: "(value <= 9).then_some(value)",
        to: "(value <= 8).then_some(value)",
        what: "nine is not a digit",
    },
    Mutant {
        lane: "kotlin-chars",
        file: KOTLIN,
        from: "pub fn is_letter_or_digit(unit: u16) -> bool {\n",
        to: "pub fn is_letter_or_digit(unit: u16) -> bool {\n    if let Some(c) = char::from_u32(u32::from(unit)) { return c.is_alphanumeric(); }\n",
        what: "letters and digits by Rust's Unicode, numerals counted",
    },
    Mutant {
        lane: "kotlin-chars",
        file: KOTLIN,
        from: ".is_some_and(|(_, last)| unit <= *last)",
        to: ".is_some_and(|(_, last)| unit < *last)",
        what: "the last unit of each run of letters left out",
    },
    Mutant {
        lane: "kotlin-chars",
        file: KOTLIN,
        from: "mapped(&tables::LOWER, unit)",
        to: "char::from_u32(u32::from(unit)).and_then(|c| c.to_lowercase().next()).and_then(|c| u16::try_from(u32::from(c)).ok()).unwrap_or(unit)",
        what: "lower case by Rust's newer Unicode",
    },
    Mutant {
        lane: "kotlin-chars",
        file: KOTLIN,
        from: "mapped(&tables::UPPER, unit)",
        to: "char::from_u32(u32::from(unit)).and_then(|c| c.to_uppercase().next()).and_then(|c| u16::try_from(u32::from(c)).ok()).unwrap_or(unit)",
        what: "upper case by Rust's newer Unicode, the first letter of a longer one",
    },
    Mutant {
        lane: "kotlin-chars",
        file: KOTLIN,
        from: "return u16::from(ascii.to_ascii_lowercase());",
        to: "return u16::from(ascii);",
        what: "an ASCII capital lowered to itself",
    },
    Mutant {
        lane: "kotlin-chars",
        file: KOTLIN,
        from: "tables::NON_SPACING_MARK.get(i)).is_some_and(|(_, last)| code_point <= *last)",
        to: "tables::NON_SPACING_MARK.get(i)).is_some_and(|(_, last)| code_point < *last)",
        what: "the last mark of each run of marks left out",
    },
    // Names as the pool matches them.
    Mutant {
        lane: "text-matching",
        file: MATCHING,
        from: "let lowered = kotlin::lowercase_char(unit);",
        to: "let lowered = unit;",
        what: "names matched in their own case",
    },
    Mutant {
        lane: "text-matching",
        file: MATCHING,
        from: "_ if !last_was_space => {",
        to: "_ => {",
        what: "a space for every mark, not one for a run",
    },
    Mutant {
        lane: "text-matching",
        file: MATCHING,
        from: "if out.ends_with(' ') {\n        out.pop();\n    }",
        to: "",
        what: "the space after the last word kept",
    },
    Mutant {
        lane: "text-matching",
        file: MATCHING,
        from: ".filter(|word| !word.is_empty())",
        to: ".filter(|_| true)",
        what: "an empty name one empty word",
    },
    // Character references.
    Mutant {
        lane: "html-text",
        file: HTML,
        from: "if 1 + kotlin::length(reference) > REACH {",
        to: "if 1 + reference.len() > REACH {",
        what: "the reach counted in bytes, not units",
    },
    Mutant {
        lane: "html-text",
        file: HTML,
        from: "if 1 + kotlin::length(reference) > REACH {",
        to: "if 1 + kotlin::length(reference) >= REACH {",
        what: "a reference at the full reach refused",
    },
    Mutant {
        lane: "html-text",
        file: HTML,
        from: "named(reference).or_else(|| named(&reference.to_ascii_lowercase()))",
        to: "named(reference)",
        what: "a name in capitals left as written",
    },
    Mutant {
        lane: "html-text",
        file: HTML,
        from: ".filter(|code| *code > 0)",
        to: ".filter(|code| *code >= 0)",
        what: "the reference to U+0000 decoded",
    },
    Mutant {
        lane: "html-text",
        file: HTML,
        from: "reference.strip_prefix('x').or_else(|| reference.strip_prefix('X'))",
        to: "reference.strip_prefix('x')",
        what: "a hexadecimal reference with a capital X read as decimal",
    },
    Mutant {
        lane: "html-text",
        file: KOTLIN,
        from: "        .or_else(|| letter(0xff21, 0xff3a))\n",
        to: "",
        what: "a full-width hexadecimal digit refused",
    },
    Mutant {
        lane: "html-text",
        file: KOTLIN,
        from: "result = result * i64::from(radix) - i64::from(value);",
        to: "result = result * 10 - i64::from(value);",
        what: "every base read as ten",
    },
    Mutant {
        lane: "banlists",
        file: WIKITEXT,
        from: r"matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}')",
        to: r"matches!(c, '\n' | '\r')",
        what: "a dot that runs on past U+0085 and U+2028",
    },
    Mutant {
        lane: "banlists",
        file: WIKITEXT,
        from: r#""" | "\r\n" | "\r" | "\u{85}" | "\u{2028}" | "\u{2029}" => true,"#,
        to: r#""" => true,"#,
        what: "an end of text that waits for the very end",
    },
    Mutant {
        lane: "banlists",
        file: WIKITEXT,
        from: r"c == '_' || kotlin::is_non_spacing_mark(u32::from(c))",
        to: r"c == '_'",
        what: "a word that ends before a mark",
    },
    Mutant {
        lane: "banlists",
        file: WIKITEXT,
        from: r".is_none_or(|c| !(c.is_ascii_alphanumeric() ||",
        to: r".is_none_or(|c| !(c.is_alphanumeric() ||",
        what: "a word boundary read by every script's letters, as before JDK 19",
    },
    Mutant {
        lane: "banlists",
        file: WIKITEXT,
        from: r"c == letter || u32::from(kotlin::lowercase_char(kotlin::uppercase_char(unit))) == u32::from(letter)",
        to: r"c == letter || c.to_ascii_lowercase() == letter",
        what: "the template's name matched in ASCII case only",
    },
    Mutant {
        lane: "banlists",
        file: WIKITEXT,
        from: r"if close > open && s[..close].ends_with('/') {",
        to: r"if false {",
        what: "a reference that closes itself read to the end of the line",
    },
    Mutant {
        lane: "banlists",
        file: WIKITEXT,
        from: r#"lazily_until(s, close + 1, "</ref>", true, nowhere)"#,
        to: r#"lazily_until(s, close + 1, "</ref>", false, nowhere)"#,
        what: "a closing reference tag in capitals missed",
    },
    Mutant {
        lane: "banlists",
        file: WIKITEXT,
        from: r#"s[stop..].starts_with("}}").then_some(stop + 2)"#,
        to: r"Some(stop + 2)",
        what: "a template call that never closes dropped",
    },
    Mutant {
        lane: "banlists",
        file: WIKITEXT,
        from: r"let close = if s[stop..].starts_with('|') { closes.of(s, stop + 1, &[']'])? } else { stop };",
        to: r"let close = stop;",
        what: "a link with shown words left as written",
    },
    Mutant {
        lane: "banlists",
        file: BANLISTS,
        from: r"let one_line = !value.contains(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}']);",
        to: r"let one_line = true;",
        what: "a field whose value runs past a line separator",
    },
    Mutant {
        lane: "banlists",
        file: BANLISTS,
        from: r"if wikitext::is_space(c) || c == '-' {",
        to: r"if wikitext::is_space(c) {",
        what: "a field name's hyphen kept",
    },
    Mutant {
        lane: "banlists",
        file: BANLISTS,
        from: r#"("no_longer_on_list", BanStatus::Unlimited),"#,
        to: r#"("no_longer_listed", BanStatus::Unlimited),"#,
        what: "the cards that came off a list not read",
    },
    Mutant {
        lane: "banlists",
        file: BANLISTS,
        from: r"let end = end.filter(|end| kotlin::compare(end, &start) != Ordering::Less);",
        to: r"",
        what: "an end before the start kept",
    },
    Mutant {
        lane: "banlists",
        file: BANLISTS,
        from: r#"        _ if title.contains("(TCG)") => Format::Tcg,
        _ if title.contains("(OCG)") => Format::Ocg,"#,
        to: r#"        _ if title.contains("(OCG)") => Format::Ocg,
        _ if title.contains("(TCG)") => Format::Tcg,"#,
        what: "a title naming both regions read as the OCG's",
    },
    Mutant {
        lane: "banlists",
        file: BANLISTS,
        from: r".trim_start_matches(['*', '#', ':', ';'])",
        to: r".trim_start_matches(['*', '#'])",
        what: "a name's leading colon or semicolon kept",
    },
    Mutant {
        lane: "banlists",
        file: BANLISTS,
        from: r"(1990..=2200).contains(*n)",
        to: r"(1990..2200).contains(*n)",
        what: "the year 2200 refused",
    },
    Mutant {
        lane: "banlists",
        file: BANLISTS,
        from: r"if kotlin::length(&w) < 3 {",
        to: r"if kotlin::length(&w) < 2 {",
        what: "two letters read as a month",
    },
    Mutant {
        lane: "banlists",
        file: BANLISTS,
        from: r"w.trim_end_matches(['s', 't', 'n', 'd', 'r', 'h'])",
        to: r"w.trim_end_matches(['s', 't'])",
        what: "a day's -th and -nd not dropped",
    },
    Mutant {
        lane: "banlists",
        file: BANLISTS,
        from: r#"lists.starts_with("Lists")"#,
        to: r#"lists.to_ascii_lowercase().starts_with("lists")"#,
        what: "a title's Lists read in any case",
    },
    Mutant {
        lane: "banlists",
        file: BANLISTS,
        from: r"out.inferred.push(name.clone());",
        to: r"",
        what: "a gap filled without saying it is inferred",
    },
    Mutant {
        lane: "banlists",
        file: BANLISTS,
        from: r"            .unwrap_or_else(|| self.list.status_of(&card.name))",
        to: r"            .unwrap_or(BanStatus::Unlimited)",
        what: "a card the names did not reach not read by its own name",
    },
    Mutant {
        lane: "banlists",
        file: BANLISTS,
        from: r"Some(card) if !by_card.iter().any(|(id, _)| *id == card.id) => by_card.push((card.id, *status)),",
        to: r"Some(card) => by_card.push((card.id, *status)),",
        what: "a card two names reach listed twice",
    },
    Mutant {
        lane: "banlists",
        file: BANLISTS,
        from: r"let title = kotlin::trim(title);",
        to: r"",
        what: "a list's title looked up untrimmed",
    },
    Mutant {
        lane: "banlists",
        file: BANLISTS,
        from: r"*place = list.clone();",
        to: r"",
        what: "a page read twice kept as it was first read",
    },
    Mutant {
        lane: "banlists",
        file: BANLISTS,
        from: r".then_with(|| kotlin::compare(&a.title, &b.title))",
        to: r"",
        what: "two lists that start one day kept in the order given",
    },
    Mutant {
        lane: "banlists",
        file: BANLISTS,
        from: r".then_with(|| kotlin::compare(&kotlin::lowercase(&a.name), &kotlin::lowercase(&b.name)))",
        to: r".then_with(|| kotlin::compare(&a.name, &b.name))",
        what: "moved cards that tie sorted with capitals first",
    },
    Mutant {
        lane: "banlists",
        file: BANLISTS,
        from: r"*status != BanStatus::Unlimited",
        to: r"true",
        what: "a card that came off on both sides carried over",
    },
    Mutant {
        lane: "banlists",
        file: BAN_WORDS,
        from: r"if unmatched.len() > 30 {",
        to: r"if unmatched.len() >= 30 {",
        what: "thirty unmatched names said to be more",
    },
    Mutant {
        lane: "banlists",
        file: BAN_WORDS,
        from: r"Some(until) if take(until, 2) == take(from, 2) => {",
        to: r"Some(until) if false => {",
        what: "a span in one century written with both years whole",
    },
    Mutant {
        lane: "banlists",
        file: BAN_WORDS,
        from: r"inferred.sort_by(|a, b| kotlin::compare(a, b));",
        to: r"",
        what: "the inferred names in the order they were carried",
    },
    Mutant {
        lane: "banlists",
        file: BAN_WORDS,
        from: r"Some(last) if s.lists.len() > 1 =>",
        to: r"Some(last) if s.lists.len() > 2 =>",
        what: "a stretch of two lists said as one",
    },
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: r#"            '\u{130}' => out.push_str("i\u{307}"),"#,
        to: r"",
        what: "a dotted capital I lowered to one letter",
    },
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: r"'\u{3a3}' => out.push(if final_sigma(&chars, at) { '\u{3c2}' } else { '\u{3c3}' }),",
        to: r"'\u{3a3}' => out.push('\u{3c3}'),",
        what: "no final sigma",
    },
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: r"matches!(c, '_' | '.' | '\'' | ':' | '\u{b7}' | '\u{2019}' | '\u{ad}')",
        to: r"matches!(c, '_' | '\'' | ':' | '\u{b7}' | '\u{2019}' | '\u{ad}')",
        what: "a full stop that ends a word",
    },
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: r"        || uppercase_code_point(code) != code",
        to: r"",
        what: "a lower-case letter not counted as having a case",
    },
    Mutant {
        lane: "kotlin-chars",
        file: KOTLIN,
        from: r"Err(_) => mapped_wide(&tables::LOWER_WIDE, code_point),",
        to: r"Err(_) => code_point,",
        what: "nothing past U+FFFF lowered",
    },
    Mutant {
        lane: "banlist-plan",
        file: BAN_STORE,
        from: "now.wrapping_sub(doc.checked) >= WEEK_MS)",
        to: "now.wrapping_sub(doc.checked) > WEEK_MS)",
        what: "a category read a week ago to the millisecond not due",
    },
    Mutant {
        lane: "banlist-plan",
        file: BAN_STORE,
        from: "        if out.contains(t) {
            continue;
        }
",
        to: "",
        what: "a page the category names twice asked for twice",
    },
    Mutant {
        lane: "banlist-plan",
        file: BAN_STORE,
        from: "kotlin::compare(end, today) != Ordering::Less",
        to: "kotlin::compare(end, today) == Ordering::Greater",
        what: "a list that ends today read as ended",
    },
    Mutant {
        lane: "banlist-plan",
        file: BAN_STORE,
        from: "checked: if titles.is_some() { now } else { doc.map_or(0, |doc| doc.checked) },",
        to: "checked: now,",
        what: "a refresh without the category said to have read it",
    },
    Mutant {
        lane: "banlist-plan",
        file: BAN_STORE,
        from: "if !listed(title) && kept(title) {",
        to: "if !listed(title) {",
        what: "an unreadable page the category no longer names kept",
    },
    Mutant {
        lane: "banlist-plan",
        file: BAN_STORE,
        from: ".unwrap_or(0) == 0)",
        to: ".unwrap_or(1) == 0)",
        what: "a member with no namespace dropped",
    },
    Mutant {
        lane: "banlist-plan",
        file: BAN_STORE,
        from: r#"members_kept(answer, |t| t.contains("Lists"))"#,
        to: "members_kept(answer, |_| true)",
        what: "every member of a banlist category kept",
    },
    Mutant {
        lane: "banlist-plan",
        file: BAN_STORE,
        from: r#"content(revision.get("*"))
        .or_else(|| content(revision.get("content")))"#,
        to: r#"content(revision.get("content"))
        .or_else(|| content(revision.get("*")))"#,
        what: "a revision's content read before its star",
    },
    Mutant {
        lane: "banlist-plan",
        file: BAN_STORE,
        from: "        Some(Element::Primitive { content, .. }) => Some(content),
",
        to: r#"        Some(Element::Primitive { content, .. }) => Some(content),
        Some(Element::Null) => Some("null"),
"#,
        what: "a null read as the word null",
    },
    Mutant {
        lane: "banlist-plan",
        file: BAN_STORE,
        from: "match json::parse_strict(answer) {",
        to: "match json::parse(answer) {",
        what: "an answer with unquoted keys read",
    },
    Mutant {
        lane: "banlist-plan",
        file: BAN_STORE,
        from: "put(&mut out, name, revision.and_then(revision_text));",
        to: "out.push((name.to_string(), revision.and_then(revision_text)));",
        what: "a page given twice kept twice",
    },
    Mutant {
        lane: "banlist-plan",
        file: BAN_STORE,
        from: "(1..=BATCH).contains(&titles.len())",
        to: "(1..BATCH).contains(&titles.len())",
        what: "a batch of fifty refused",
    },
    Mutant {
        lane: "banlist-plan",
        file: YUGIPEDIA,
        from: r#"crate::kotlin::trim(page).replace(' ', "_")"#,
        to: r#"page.replace(' ', "_")"#,
        what: "a title not trimmed",
    },
    Mutant {
        lane: "banlist-plan",
        file: YUGIPEDIA,
        from: r#"const SAFE: &[u8] = b"-_.~:/()!,'*;@";"#,
        to: r#"const SAFE: &[u8] = b"-_.~:/()!,'*;@%";"#,
        what: "a percent sign left unescaped",
    },
    Mutant {
        lane: "banlist-plan",
        file: REGIONS,
        from: "let same = absent.len() == card.absent_from.len() && absent.iter().all(|a| card.absent_from.contains(*a));",
        to: "let same = false;",
        what: "a card already marked absent made again",
    },
    Mutant {
        lane: "banlist-plan",
        file: REGIONS,
        from: r#".strip_suffix(" (card)")"#,
        to: r#".strip_suffix("(card)")"#,
        what: "a card disambiguation dropped without its space",
    },
    Mutant {
        lane: "banlist-plan",
        file: REGIONS,
        from: "now.wrapping_sub(self.checked) > WEEK_MS",
        to: "now.wrapping_sub(self.checked) >= WEEK_MS",
        what: "the categories due a refresh at a week to the millisecond",
    },
    Mutant {
        lane: "banlist-plan",
        file: REGIONS,
        from: "        self.tcg.is_empty() || self.ocg.is_empty()
",
        to: "        self.tcg.is_empty() && self.ocg.is_empty()
",
        what: "one category unread taken as enough",
    },
    Mutant {
        lane: "decks",
        file: DECK,
        from: "DeckSection::ENTRIES.iter().map(|s| self.section(*s)",
        to: "[DeckSection::Main].iter().map(|s| self.section(*s)",
        what: "copies counted in the Main Deck only",
    },
    Mutant {
        lane: "decks",
        file: DECK,
        from: "DeckSection::Extra => out.extra = cards,",
        to: "DeckSection::Extra => out.side = cards,",
        what: "the Extra Deck replaced in the Side Deck's place",
    },
    Mutant {
        lane: "decks",
        file: DECK,
        from: "self.total_cards() == 0",
        to: "self.main.is_empty()",
        what: "a deck with an empty Main Deck called empty",
    },
    Mutant {
        lane: "decks",
        file: DECK,
        from: "pub const MAX_COPIES: usize = 3;",
        to: "pub const MAX_COPIES: usize = 4;",
        what: "four copies allowed",
    },
    Mutant {
        lane: "kotlin-numbers",
        file: KOTLIN,
        from: "let shortest = format!(\"{:e}\", value.abs());\n    let closest = format!(\"{:.*e}\", shortest_length(&shortest) - 1, value.abs());\n    let scientific = if closest.parse::<f32>()",
        to: "let shortest = format!(\"{:e}\", f64::from(value.abs()));\n    let closest = format!(\"{:.*e}\", shortest_length(&shortest) - 1, value.abs());\n    let scientific = if closest.parse::<f32>()",
        what: "a float written with its widened double's digits",
    },
    Mutant {
        lane: "kotlinx-typed",
        file: "crates/neue-core/src/kotlinx.rs",
        from: "for (key, value) in commas(object(element)?)?.entries() {",
        to: "for (key, value) in object(element)?.entries() {",
        what: "a map that misses a comma read as a class is",
    },
    Mutant {
        lane: "kotlinx-typed",
        file: "crates/neue-core/src/kotlinx.rs",
        from: "for (key, value) in commas(source)?.entries() {",
        to: "for (key, value) in source.entries() {",
        what: "a class named last, read from a tree that misses a comma",
    },
    Mutant {
        lane: "kotlinx-typed",
        file: "crates/neue-core/src/kotlinx.rs",
        from: "if object.has_null_key() {",
        to: "if false {",
        what: "a key that is the word null read as text",
    },
    Mutant {
        lane: "kotlinx-typed",
        file: "crates/neue-core/src/kotlinx.rs",
        from: "Element::Object(object) if object.is_broken() => Err",
        to: "Element::Object(object) if object.is_broken() && false => Err",
        what: "an object that is no JSON read as one with nothing in it",
    },
    Mutant {
        lane: "kotlinx-typed",
        file: "crates/neue-core/src/json.rs",
        from: "if self.skip().is_ok() {",
        to: "if false {",
        what: "a document refused for a part no class knows that is no JSON",
    },
    Mutant {
        lane: "kotlinx-typed",
        file: "crates/neue-core/src/json.rs",
        from: "Some(c) if self.stream && !matches!(c, ']' | ':') => object.loose = true,",
        to: "Some(_) if false => object.loose = true,",
        what: "a class refused for a comma it misses",
    },
    Mutant {
        lane: "kotlinx-typed",
        file: KOTLINX,
        from: "if text.eq_ignore_ascii_case(\"true\") {",
        to: "if text == \"true\" {",
        what: "a Boolean in capitals refused",
    },
    Mutant {
        lane: "kotlinx-typed",
        file: KOTLINX,
        from: "if *is_string || config.is_lenient => Ok(content.clone()),",
        to: "if *is_string => Ok(content.clone()),",
        what: "an unquoted string refused when lenient",
    },
    Mutant {
        lane: "kotlinx-typed",
        file: KOTLINX,
        from: "json::parse_skipping(text, !config.is_lenient);",
        to: "json::parse_skipping(text, false);",
        what: "an unquoted key read when not lenient",
    },
    Mutant {
        lane: "kotlinx-typed",
        file: KOTLINX,
        from: "if !out.contains(&item) {",
        to: "if true {",
        what: "a set keeping a value twice",
    },
    Mutant {
        lane: "kotlinx-typed",
        file: KOTLINX,
        from: "Occupied(at) => out[*at.get()].1 = value,",
        to: "Occupied(_) => out.push((key, value)),",
        what: "a map keeping a key twice",
    },
    Mutant {
        lane: "kotlinx-typed",
        file: KOTLINX,
        from: "!names.contains(&content.as_str())",
        to: "true",
        what: "every enum name coerced to the default",
    },
    Mutant {
        lane: "kotlinx-typed",
        file: KOTLINX,
        from: "$field = if config.coerce_input_values\n",
        to: "$field = if true\n",
        what: "every null coerced, whatever the setting",
    },
    Mutant {
        lane: "kotlinx-typed",
        file: KOTLINX,
        from: "let left_out = !config.encode_defaults\n",
        to: "let left_out = true\n",
        what: "defaults left out when every property is to be written",
    },
    Mutant {
        lane: "kotlinx-typed",
        file: KOTLINX,
        from: "let null_left_out = !config.explicit_nulls &&",
        to: "let null_left_out = false &&",
        what: "a null written when explicitNulls is off",
    },
    Mutant {
        lane: "kotlinx-typed",
        file: KOTLINX,
        from: "(@always always) => { true };",
        to: "(@always always) => { false };",
        what: "an @EncodeDefault property left out at its default",
    },
    Mutant {
        lane: "kotlinx-typed",
        file: KOTLINX,
        from: "    (@never never) => { true };",
        to: "    (@never never) => { false };",
        what: "an @EncodeDefault(NEVER) property written at its default when defaults are written",
    },
    Mutant {
        lane: "kotlinx-typed",
        file: KOTLINX,
        from: "Some(null) if !$config.explicit_nulls => Ok(null),",
        to: "Some(null) => Ok(null),",
        what: "a missing nullable property read as null when explicitNulls is on",
    },
    Mutant {
        lane: "kotlinx-typed",
        file: KOTLINX,
        from: "if let Some((_, value)) = entries.next().filter(|(key, _)| *key == config.class_discriminator) {",
        to: "if let Some((_, value)) = entries.next().filter(|_| false) {",
        what: "a sealed class always read through a tree",
    },
    Mutant {
        lane: "kotlinx-typed",
        file: JSON,
        from: "        out.push_str(\"    \");",
        to: "        out.push_str(\"  \");",
        what: "pretty printing two spaces a level",
    },
    // Kotlin's strings.
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: "text.encode_utf16().count()",
        to: "text.chars().count()",
        what: "a length in characters, not UTF-16 units",
    },
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: "text.trim_matches(is_whitespace_char)",
        to: "text.trim_matches(char::is_whitespace)",
        what: "trim by Rust's whitespace",
    },
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: "text.trim_start_matches(is_whitespace_char)",
        to: "text.trim_start_matches(char::is_whitespace)",
        what: "trimStart by Rust's whitespace",
    },
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: "text.trim_end_matches(is_whitespace_char)",
        to: "text.trim_end_matches(char::is_whitespace)",
        what: "trimEnd by Rust's whitespace",
    },
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: "text.chars().all(is_whitespace_char)",
        to: "text.chars().all(char::is_whitespace)",
        what: "isBlank by Rust's whitespace",
    },
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: "left.encode_utf16().cmp(right.encode_utf16())",
        to: "left.cmp(right)",
        what: "strings ordered by code point, not by UTF-16 unit",
    },
    // Kotlin's toInt.
    Mutant {
        lane: "kotlin-int-parse",
        file: KOTLIN,
        from: "0x002b => {}\n            _ => return Err(NumberFormatError),",
        to: "0x002b => return Err(NumberFormatError),\n            _ => return Err(NumberFormatError),",
        what: "a plus sign refused",
    },
    Mutant {
        lane: "kotlin-int-parse",
        file: KOTLIN,
        from: "let value = digit(unit)\n        .or_else(",
        to: "let value = char::from_u32(u32::from(unit)).and_then(|c| c.to_digit(10))\n        .or_else(",
        what: "ASCII digits only",
    },
    Mutant {
        lane: "kotlin-int-parse",
        file: KOTLIN,
        from: "let limit = if negative { i64::from(i32::MIN) } else { -i64::from(i32::MAX) };",
        to: "let limit = -i64::from(i32::MAX);",
        what: "the least Int refused",
    },
    Mutant {
        lane: "kotlin-int-parse",
        file: KOTLIN,
        from: "        if units.peek().is_none() {\n            return Err(NumberFormatError);\n        }\n",
        to: "",
        what: "a sign alone read as zero",
    },
    // Base45.
    Mutant {
        lane: "base45",
        file: BASE45,
        from: "pub const ALPHABET: &str = \"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:\";",
        to: "pub const ALPHABET: &str = \"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ %$*+-./:\";",
        what: "two symbols of the alphabet changed places",
    },
    Mutant {
        lane: "base45",
        file: BASE45,
        from: "let n = usize::from(pair[0]) * 256 + usize::from(pair[1]);",
        to: "let n = usize::from(pair[1]) * 256 + usize::from(pair[0]);",
        what: "a pair's bytes in the other order",
    },
    Mutant {
        lane: "base45",
        file: BASE45,
        from: "if digits.len() % 3 == 1 {",
        to: "if false {",
        what: "a lone last character let through",
    },
    Mutant {
        lane: "base45",
        file: BASE45,
        from: "let [high, low] = u16::try_from(n).ok()?.to_be_bytes();",
        to: "let [high, low] = (n as u16).to_be_bytes();",
        what: "three characters above two bytes wrapped, not refused",
    },
    Mutant {
        lane: "base45",
        file: BASE45,
        from: "out.push(u8::try_from(first + second * 45).ok()?);",
        to: "out.push((first + second * 45) as u8);",
        what: "a last two characters above one byte wrapped, not refused",
    },
    // The hand odds.
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "sum.wrapping_add(group.size)",
        to: "sum.saturating_add(group.size)",
        what: "a sum of group sizes that stops at the largest Int instead of wrapping",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: ".all(|c| c.min <= 0)",
        to: ".all(|c| c.min < 0)",
        what: "an empty hand that fails \"at least none\"",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "merged[at].max = merged[at].max.min(constraint.max);",
        to: "merged[at].max = constraint.max;",
        what: "a second constraint on a group replacing the first's most",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "merged[at].min = merged[at].min.max(constraint.min);",
        to: "merged[at].min = constraint.min;",
        what: "a second constraint on a group replacing the first's least",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: ".unwrap_or(0).max(0);",
        to: ".unwrap_or(0);",
        what: "a group of fewer than no cards kept as it is",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "if constrained_total > deck_size {",
        to: "if constrained_total >= deck_size {",
        what: "a deck that is all constrained groups refused",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "let hand = hand_size.clamp(0, deck_size);",
        to: "let hand = hand_size.max(0);",
        what: "a hand larger than the deck",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "let kk = k.min(n - k);",
        to: "let kk = k;",
        what: "the binomial's product taken the long way round, which rounds differently",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "result = result * f64::from(n - kk + i) / f64::from(i);",
        to: "result *= f64::from(n - kk + i) / f64::from(i);",
        what: "the binomial divided before it is multiplied, which rounds differently",
    },
    // The version.
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "let whole = kotlin::trim(raw);",
        to: "let whole = raw.trim();",
        what: "the tag trimmed by Rust's whitespace",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "let trimmed = trimmed.strip_prefix('V').unwrap_or(trimmed);",
        to: "let trimmed = trimmed.strip_prefix('v').unwrap_or(trimmed);",
        what: "a second small v taken, and a capital one never",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "match trimmed.find(['-', '+']) {",
        to: "match trimmed.find('-') {",
        what: "build metadata after a plus read as part of the numbers",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "part.encode_utf16().all(kotlin::is_digit);",
        to: "part.bytes().all(|b| b.is_ascii_digit());",
        what: "ASCII digits only in a version",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "Some(kotlin::to_int(part)?)",
        to: "kotlin::to_int(part).ok()",
        what: "a number too large for an Int read as a word, where Kotlin throws",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "numbers.into_iter().map_while(|number| number).collect(),",
        to: "numbers.into_iter().flatten().collect(),",
        what: "the numbers after a word still counted",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "(None, Some(_)) => Ordering::Greater,",
        to: "(None, Some(_)) => Ordering::Less,",
        what: "a release put before its own pre-release",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "(Some(mine), Some(theirs)) => kotlin::compare(mine, theirs),",
        to: "(Some(mine), Some(theirs)) => mine.cmp(theirs),",
        what: "two pre-releases ordered by code point",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "let theirs = other.numbers.get(i).copied().unwrap_or(0);",
        to: "let theirs = other.numbers.get(i).copied().unwrap_or(-1);",
        what: "a missing number less than zero, so 1.2.0 is newer than 1.2",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "Ok(candidate.compare(&current) == Ordering::Greater)",
        to: "Ok(candidate.compare(&current) != Ordering::Less)",
        what: "the same version offered as an update",
    },
    // SHA-256.
    Mutant {
        lane: "sha256",
        file: SHA256,
        from: "const DIGITS: &[u8; 16] = b\"0123456789abcdef\";",
        to: "const DIGITS: &[u8; 16] = b\"0123456789ABCDEF\";",
        what: "the digest in capitals",
    },
    Mutant {
        lane: "sha256",
        file: SHA256,
        from: "out.push(char::from(DIGITS[usize::from(byte >> 4)]));",
        to: "out.push(char::from(DIGITS[usize::from(byte & 0xf)]));",
        what: "a byte's low half written twice",
    },
    // Wrong ports that every case once passed. An attack on the lanes as they first stood wrote 166 more wrong
    // ports, and 45 of them passed. These are the mistakes among those that fit one replacement, each with a case in
    // `ParityLanes.kt` that now tells it from Kotlin.
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: "    u16::try_from(u32::from(c)).is_ok_and(is_whitespace)",
        to: "    is_whitespace(c as u16)",
        what: "a character cut to sixteen bits before it is asked whether it is a space: U+12000 trims as U+2000",
    },
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: "    u16::try_from(u32::from(c)).is_ok_and(is_whitespace)",
        to: concat!(
            "    matches!(\n",
            "        c,\n",
            "        '\\t'..='\\r'\n",
            "            | '\\u{1c}'..=' '\n",
            "            | '\\u{a0}'\n",
            "            | '\\u{1680}'\n",
            "            | '\\u{2000}'..='\\u{2009}'\n",
            "            | '\\u{2028}'\n",
            "            | '\\u{2029}'\n",
            "            | '\\u{202f}'\n",
            "            | '\\u{205f}'\n",
            "            | '\\u{3000}'\n",
            "    )",
        ),
        what: "whitespace in text from a list of its own, one short at the hair space U+200A",
    },
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: "    left.encode_utf16().cmp(right.encode_utf16())",
        to: concat!(
            "    let first = |c: char| c.encode_utf16(&mut [0; 2])[0];\n",
            "    left.chars().map(first).cmp(right.chars().map(first))",
        ),
        what: "order by each character's first UTF-16 unit alone: two emoji of one block are equal",
    },
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: "    left.encode_utf16().cmp(right.encode_utf16())",
        to: concat!(
            "    if left.len() == right.len() {\n",
            "        return left.cmp(right);\n",
            "    }\n",
            "    left.encode_utf16().cmp(right.encode_utf16())",
        ),
        what: "a fast path: texts of one length in bytes ordered as bytes",
    },
    Mutant {
        lane: "kotlin-int-parse",
        file: KOTLIN,
        from: concat!(
            "    let limit = if negative { i64::from(i32::MIN) } else { -i64::from(i32::MAX) };\n",
            "    let mut result: i64 = 0;\n",
            "    for unit in units {\n",
            "        let value = digit_in(unit, radix).ok_or(NumberFormatError)?;\n",
            "        result = result * i64::from(radix) - i64::from(value);\n",
            "        if result < limit {\n",
            "            return Err(NumberFormatError);\n",
            "        }\n",
            "    }\n",
            "    i32::try_from(if negative { result } else { -result })",
        ),
        to: concat!(
            "    let mut result: i64 = 0;\n",
            "    for unit in units {\n",
            "        let value = digit_in(unit, radix).ok_or(NumberFormatError)?;\n",
            "        result = result.wrapping_mul(i64::from(radix)).wrapping_sub(i64::from(value));\n",
            "    }\n",
            "    i32::try_from(if negative { result } else { result.wrapping_neg() })",
        ),
        what: "the number summed in a wrapping i64 and checked once at the end: 2^64 + 1 reads as 1",
    },
    Mutant {
        lane: "kotlin-int-parse",
        file: KOTLIN,
        from: concat!(
            "    if first < u16::from(b'0') {\n",
            "        match first {\n",
            "            0x002d => negative = true,\n",
        ),
        to: concat!(
            "    if first < u16::from(b'0') || first == 0x2212 {\n",
            "        match first {\n",
            "            0x002d | 0x2212 => negative = true,\n",
        ),
        what: "the minus sign U+2212 taken as a minus",
    },
    Mutant {
        lane: "kotlin-int-parse",
        file: KOTLIN,
        from: concat!(
            "    if first < u16::from(b'0') {\n",
            "        match first {\n",
            "            0x002d => negative = true,\n",
            "            0x002b => {}\n",
        ),
        to: concat!(
            "    if first < u16::from(b'0') || first == 0xff0d || first == 0xff0b {\n",
            "        match first {\n",
            "            0x002d | 0xff0d => negative = true,\n",
            "            0x002b | 0xff0b => {}\n",
        ),
        what: "the fullwidth plus and minus taken as signs, as the fullwidth digits are digits",
    },
    Mutant {
        lane: "kotlin-int-parse",
        file: KOTLIN,
        from: "    let mut units = text.encode_utf16().peekable();",
        to: "    let mut units = text.chars().map(|c| c as u16).peekable();",
        what: "a digit read from a character cut to sixteen bits: U+10037 reads as 7",
    },
    Mutant {
        lane: "base45",
        file: BASE45,
        from: "text.bytes().map(value).collect::<Option<_>>()?",
        to: "text.chars().map(|c| value(c as u8)).collect::<Option<_>>()?",
        what: "each character cut to a byte before it is looked up: U+0142 reads as B",
    },
    Mutant {
        lane: "base45",
        file: BASE45,
        from: "let digits: Vec<u32> = text.bytes()",
        to: "let digits: Vec<u32> = text.trim_matches(['\\t', '\\n', '\\r']).bytes()",
        what: "tabs and line ends round the text let through",
    },
    Mutant {
        lane: "base45",
        file: BASE45,
        from: concat!(
            "    let mut out = Vec::with_capacity(digits.len() / 3 * 2 + usize::from(digits.len() % 3 == 2));\n",
            "    let mut threes = digits.chunks_exact(3);\n",
            "    for three in &mut threes {\n",
            "        let n = three[0] + three[1] * 45 + three[2] * 2025;\n",
            "        let [high, low] = u16::try_from(n).ok()?.to_be_bytes();\n",
            "        out.push(high);\n",
            "        out.push(low);\n",
            "    }\n",
            "    if let [first, second] = threes.remainder() {\n",
            "        out.push(u8::try_from(first + second * 45).ok()?);\n",
            "    }\n",
            "    Some(out)\n",
        ),
        to: concat!(
            "    thread_local! {\n",
            "        static OUT: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };\n",
            "    }\n",
            "    OUT.with(|kept| {\n",
            "        let mut out = kept.borrow_mut();\n",
            "        let mut threes = digits.chunks_exact(3);\n",
            "        for three in &mut threes {\n",
            "            let n = three[0] + three[1] * 45 + three[2] * 2025;\n",
            "            let [high, low] = u16::try_from(n).ok()?.to_be_bytes();\n",
            "            out.push(high);\n",
            "            out.push(low);\n",
            "        }\n",
            "        if let [first, second] = threes.remainder() {\n",
            "            out.push(u8::try_from(first + second * 45).ok()?);\n",
            "        }\n",
            "        Some(std::mem::take(&mut *out))\n",
            "    })\n",
        ),
        what: "decode's bytes gathered in a buffer kept between calls, which a refused text leaves half filled",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: concat!(
            "        for part in kotlin::split(numeric, '.') {\n",
            "            let digits = !part.is_empty() && part.encode_utf16().all(kotlin::is_digit);\n",
            "            numbers.push(if digits { Some(kotlin::to_int(part)?) } else { None });\n",
            "        }\n",
        ),
        to: concat!(
            "        for part in kotlin::split(numeric, '.') {\n",
            "            let digits = !part.is_empty() && part.encode_utf16().all(kotlin::is_digit);\n",
            "            if !digits && numbers.is_empty() {\n",
            "                return Ok(Self::unknown());\n",
            "            }\n",
            "            numbers.push(if digits { Some(kotlin::to_int(part)?) } else { None });\n",
            "        }\n",
        ),
        what: "unknown as soon as the first segment is no number, before a later segment too large for an Int is read",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: concat!(
            "        let current = Self::parse(current)?;\n",
            "        let candidate = Self::parse(candidate)?;\n",
            "        if current.is_unknown() || candidate.is_unknown() {\n",
            "            return Ok(false);\n",
            "        }\n",
        ),
        to: concat!(
            "        let current = Self::parse(current)?;\n",
            "        if current.is_unknown() {\n",
            "            return Ok(false);\n",
            "        }\n",
            "        let candidate = Self::parse(candidate)?;\n",
            "        if candidate.is_unknown() {\n",
            "            return Ok(false);\n",
            "        }\n",
        ),
        what: "isNewer answers false for an unknown current version before it reads the candidate",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "            (Some(mine), Some(theirs)) => kotlin::compare(mine, theirs),\n",
        to: concat!(
            "            (Some(mine), Some(theirs)) => {\n",
            "                let identifiers = |text: &str| -> Vec<(bool, i32, String)> {\n",
            "                    text.split('.')\n",
            "                        .map(|part| match kotlin::to_int_or_null(part) {\n",
            "                            Some(number) => (false, number, String::new()),\n",
            "                            None => (true, 0, part.to_string()),\n",
            "                        })\n",
            "                        .collect()\n",
            "                };\n",
            "                identifiers(mine).cmp(&identifiers(theirs))\n",
            "            }\n",
        ),
        what: "two pre-releases in semver's order: numbers by value, so beta.2 before beta.10",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "match trimmed.find(['-', '+']) {",
        to: "match trimmed.chars().position(|c| c == '-' || c == '+') {",
        what: "the pre-release cut at a character index used as a byte index",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "part.encode_utf16().all(kotlin::is_digit);",
        to: "part.chars().all(char::is_numeric);",
        what: "a segment counted as a number when Rust calls its characters numeric: superscripts and Roman numerals",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "part.encode_utf16().all(kotlin::is_digit);",
        to: "part.chars().all(|c| kotlin::is_digit(c as u16));",
        what: "a segment's digits asked of each character cut to sixteen bits",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "if current.is_unknown() || candidate.is_unknown() {",
        to: "if current.is_unknown() {",
        what: "isNewer does not ask whether the candidate is unknown: the development build is offered an unreadable tag",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "        let current = Self::parse(current)?;\n",
        to: concat!(
            "        if current == candidate {\n",
            "            return Ok(false);\n",
            "        }\n",
            "        let current = Self::parse(current)?;\n",
        ),
        what: "isNewer answers false for the same text twice before it reads either",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "    if deck_size <= 0 {",
        to: "    if deck_size < 0 {",
        what: "an empty deck let through: only a deck of less than none is refused",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: concat!(
            "    if deck_size <= 0 {\n",
            "        return 0.0;\n",
            "    }\n",
            "    // `coerceIn(0, deckSize)`.\n",
            "    let hand = hand_size.clamp(0, deck_size);\n",
            "    if hand == 0 {\n",
            "        return if query.constraints.iter().all(|c| c.min <= 0) { 1.0 } else { 0.0 };\n",
            "    }\n",
        ),
        to: concat!(
            "    if hand_size <= 0 {\n",
            "        return if query.constraints.iter().all(|c| c.min <= 0) { 1.0 } else { 0.0 };\n",
            "    }\n",
            "    if deck_size <= 0 {\n",
            "        return 0.0;\n",
            "    }\n",
            "    // `coerceIn(0, deckSize)`.\n",
            "    let hand = hand_size.min(deck_size);\n",
        ),
        what: "the empty hand answered before the empty deck",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "    if hand == 0 {",
        to: "    if hand_size == 0 {",
        what: "the empty hand's answer only for a hand of exactly none",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: concat!(
            "    if hand == 0 {\n",
            "        return if query.constraints.iter().all(|c| c.min <= 0) { 1.0 } else { 0.0 };\n",
            "    }\n",
        ),
        to: "",
        what: "no answer of its own for the empty hand: it goes through the sum",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: concat!(
            "    let mut keys: Vec<&str> = Vec::new();\n",
            "    let mut merged: Vec<Merged> = Vec::new();\n",
            "    for constraint in &query.constraints {\n",
            "        if let Some(at) = keys.iter().position(|key| *key == constraint.group_key) {\n",
            "            merged[at].min = merged[at].min.max(constraint.min);\n",
            "            merged[at].max = merged[at].max.min(constraint.max);\n",
            "        } else {\n",
            "            keys.push(&constraint.group_key);\n",
            "            let size = group_sizes.get(&constraint.group_key).copied().unwrap_or(0).max(0);\n",
            "            merged.push(Merged { min: constraint.min, max: constraint.max, size });\n",
            "        }\n",
            "    }\n",
        ),
        to: concat!(
            "    let mut by_key: BTreeMap<&str, Merged> = BTreeMap::new();\n",
            "    for constraint in &query.constraints {\n",
            "        if let Some(group) = by_key.get_mut(constraint.group_key.as_str()) {\n",
            "            group.min = group.min.max(constraint.min);\n",
            "            group.max = group.max.min(constraint.max);\n",
            "        } else {\n",
            "            let size = group_sizes.get(&constraint.group_key).copied().unwrap_or(0).max(0);\n",
            "            by_key.insert(&constraint.group_key, Merged { min: constraint.min, max: constraint.max, size });\n",
            "        }\n",
            "    }\n",
            "    let mut merged: Vec<Merged> = by_key.into_values().collect();\n",
        ),
        what: "the groups visited in the order of their keys, not in the order they were first named",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: concat!("    for group in &mut merged {\n", "        group.min = group.min.max(0);\n", "    }\n",),
        to: concat!(
            "    merged.reverse();\n",
            "    for group in &mut merged {\n",
            "        group.min = group.min.max(0);\n",
            "    }\n",
        ),
        what: "the groups visited last named first",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "    for k in group.min..=high {",
        to: "    for k in (group.min..=high).rev() {",
        what: "each group's copies counted downward",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "        *favourable += product * binomial(rest, from_rest);",
        to: "        *favourable = product.mul_add(binomial(rest, from_rest), *favourable);",
        what: "the sum with a fused multiply-add",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "    (favourable / denominator).clamp(0.0, 1.0)",
        to: "    (favourable / denominator).max(0.0).min(1.0)",
        what: "coerceIn as max then min, which turns not-a-number into 0",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "deck_size.wrapping_sub(constrained_total)",
        to: "deck_size.saturating_sub(constrained_total)",
        what: "the rest of the deck by a subtraction that saturates where Kotlin's wraps",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "deck_size.wrapping_sub(constrained_total)",
        to: "deck_size - constrained_total",
        what: "the rest of the deck by a plain subtraction: a panic where Kotlin wraps",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: concat!("        if from_rest < 0 || from_rest > rest {\n", "            return;\n", "        }\n",),
        to: "",
        what: "no guard on the cards drawn from the rest: an infinite product times zero is not-a-number",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "keys.iter().position(|key| *key == constraint.group_key)",
        to: "keys.iter().position(|key| key.eq_ignore_ascii_case(&constraint.group_key))",
        what: "group keys matched ignoring case when constraints are merged",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: concat!(
            "    let kk = k.min(n - k);\n",
            "    let mut result = 1.0;\n",
            "    for i in 1..=kk {\n",
            "        result = result * f64::from(n - kk + i) / f64::from(i);\n",
            "    }\n",
            "    result\n",
        ),
        to: concat!(
            "    let kk = k.min(n - k);\n",
            "    // Rows of Pascal's triangle are asked for again and again.\n",
            "    thread_local! {\n",
            "        static MEMO: std::cell::RefCell<std::collections::HashMap<(u16, u16), f64>> = std::cell::RefCell::default();\n",
            "    }\n",
            "    let key = (n as u16, kk as u16);\n",
            "    if let Some(known) = MEMO.with(|memo| memo.borrow().get(&key).copied()) {\n",
            "        return known;\n",
            "    }\n",
            "    let mut result = 1.0;\n",
            "    for i in 1..=kk {\n",
            "        result = result * f64::from(n - kk + i) / f64::from(i);\n",
            "    }\n",
            "    MEMO.with(|memo| memo.borrow_mut().insert(key, result));\n",
            "    result\n",
        ),
        what: "binomials remembered under a sixteen-bit key: C(65541, 2) answers as C(5, 2) once that was asked",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "        if let Some(at) = keys.iter().position(|key| *key == constraint.group_key) {",
        to: "        if let Some(at) = keys.len().checked_sub(1).filter(|last| keys[*last] == constraint.group_key) {",
        what: "constraints on one group merged only when they follow one another",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: ".all(|c| c.min <= 0)",
        to: ".all(|c| c.min == 0)",
        what: "the empty hand meets a constraint only when its least is exactly none",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "    if hand == 0 {\n",
        to: concat!(
            "    if query.constraints.is_empty() {\n",
            "        return 1.0;\n",
            "    }\n",
            "    if hand == 0 {\n",
        ),
        what: "a question with no constraints answered 1 at once, where Kotlin's division is not-a-number",
    },
    Mutant {
        lane: "sha256",
        file: SHA256,
        from: "    hex(text.as_bytes())",
        to: "    hex(text.strip_prefix('\\u{feff}').unwrap_or(text).as_bytes())",
        what: "a byte order mark at the start of the text left out",
    },
    Mutant {
        lane: "sha256",
        file: SHA256,
        from: "    Sha256::digest(bytes).into()",
        to: "    Sha256::digest(&bytes[..bytes.len().min(1 << 20)]).into()",
        what: "only the first mebibyte hashed",
    },
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: "    text.split(delimiter)",
        to: "    text.split_terminator(delimiter)",
        what: "a last empty part dropped, as split_terminator drops it",
    },
    Mutant {
        lane: "store-rows",
        file: MAPPER,
        from: "i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])",
        to: "i32::try_from(value).unwrap_or(i32::MAX)",
        what: "a number past 32 bits held at the largest, not cut to its low bits",
    },
    Mutant {
        lane: "store-rows",
        file: MAPPER,
        from: ".map(kotlin::trim).filter(|part| !part.is_empty())",
        to: ".filter(|part| !part.is_empty())",
        what: "a list's parts kept with their spaces",
    },
    Mutant {
        lane: "store-rows",
        file: MAPPER,
        from: "tcg_ban_status: BanStatus::value_of(&row.tcg_ban_status).unwrap_or(BanStatus::Unlimited),",
        to: "tcg_ban_status: BanStatus::value_of(&row.tcg_ban_status.to_uppercase()).unwrap_or(BanStatus::Unlimited),",
        what: "a status read in any case",
    },
    Mutant {
        lane: "store-rows",
        file: STORE_DECKS,
        from: "ORDER BY updatedAtEpochMs DESC",
        to: "ORDER BY updatedAtEpochMs ASC",
        what: "the library listed the first saved first",
    },
    Mutant {
        lane: "store-rows",
        file: STORE_DECKS,
        from: "let created = there.map_or(now, |(created, _)| created);",
        to: "let created = there.map_or(now, |_| now);",
        what: "a deck saved again takes the time of this save as its first",
    },
    Mutant {
        lane: "store-rows",
        file: STORE_DECKS,
        from: "match json::parse_strict(&raw?).ok()? {",
        to: "match json::parse(&raw?).ok()? {",
        what: "a payload read leniently",
    },
    Mutant {
        lane: "store-rows",
        file: SCHEMA,
        from: "    -- Phase B (1.1.0, migrations/3.sqm): release data. Appended, never reordered: a migrated table has them last.\n",
        to: "",
        what: "a new table's text without the comment the app's has",
    },
    Mutant {
        lane: "store-rows",
        file: SCHEMA,
        from: "\"CREATE INDEX cardEntity_name ON cardEntity(name)\",",
        to: "\"CREATE INDEX cardEntity_name ON cardEntity(name, id)\",",
        what: "an index on another column",
    },
    Mutant {
        lane: "store-rows",
        file: SCHEMA,
        from: "\"ALTER TABLE cardEntity ADD COLUMN formats TEXT NOT NULL DEFAULT ''\",",
        to: "\"ALTER TABLE cardEntity ADD COLUMN formats TEXT DEFAULT ''\",",
        what: "a migrated column that may be null",
    },
    Mutant {
        lane: "store-rows",
        file: SCHEMA,
        from: "if step >= from && step < to {",
        to: "if step >= from && step <= to {",
        what: "a migration run past the version asked for",
    },
    Mutant {
        lane: "store-rows",
        file: STORE_CARDS,
        from: "                r.tcg_date,\n                r.ocg_date,",
        to: "                r.ocg_date,\n                r.tcg_date,",
        what: "two columns of the pool written in each other's place",
    },
    Mutant {
        lane: "store-rows",
        file: STORE_CARDS,
        from: "transaction.execute(\"DELETE FROM cardEntity\", [])?;",
        to: "",
        what: "the old pool kept under the new one",
    },
    Mutant {
        lane: "store-rows",
        file: STORE_CARDS,
        from: "\"SELECT count(*) FROM cardEntity\"",
        to: "\"SELECT count(*) FROM cardEntity WHERE id > 0\"",
        what: "a card with a negative passcode not counted",
    },
    Mutant {
        lane: "stored-docs",
        file: GENERATED,
        from: r#""phoneOverview" => pub phone_overview: bool = phone_card_size == "STANDARD","#,
        to: r#""phoneOverview" => pub phone_overview: bool = true,"#,
        what: "the phone's overview on whatever the card size",
    },
    Mutant {
        lane: "backup-paths",
        file: PATHS,
        from: "    \"lab\",\n",
        to: "",
        what: "a device's own folder taken from a backup",
    },
    Mutant {
        lane: "backup-paths",
        file: PATHS,
        from: "        || rel.starts_with(\"crews/\")\n",
        to: "",
        what: "a crew's log, this device's alone, taken from outside",
    },
    Mutant {
        lane: "backup-paths",
        file: PATHS,
        from: "(parts[2] == \"items.json\" || parts[2] == \"archive.json\")",
        to: "parts[2] == \"items.json\"",
        what: "a brain's archive kept off the other devices",
    },
    Mutant {
        lane: "backup-paths",
        file: PATHS,
        from: "s.is_empty() || s == \".\" || s == \"..\" || s.starts_with('.')",
        to: "s.is_empty() || s == \".\" || s == \"..\"",
        what: "a hidden name written from a backup",
    },
    Mutant {
        lane: "backup-paths",
        file: PATHS,
        from: "!(parts.len() >= 2 && parts[1] == \"takes\")",
        to: "!(parts.len() > 2 && parts[1] == \"takes\")",
        what: "a take's folder named alone taken as no take",
    },
    Mutant {
        lane: "backup-paths",
        file: PATHS,
        from: "let well_formed = (1..=10).contains(&bytes.len())",
        to: "let well_formed = (1..=9).contains(&bytes.len())",
        what: "a ten-digit passcode's script left behind",
    },
    Mutant {
        lane: "backup-paths",
        file: PATHS,
        from: "if name.starts_with(\"deckversions/\") && is_safe {",
        to: "if name.starts_with(\"deckversions/\") && is_safe && name.ends_with(\".json\") {",
        what: "a version's other files skipped where Kotlin puts them back",
    },
    Mutant {
        lane: "backup-paths",
        file: BACKUP,
        from: "        if !(c == ' ' && closed.ends_with(' ')) {",
        to: "        if !(c == ' ' && closed.is_empty()) {",
        what: "a reason's spaces left in the name",
    },
    Mutant {
        lane: "backup-paths",
        file: BACKUP,
        from: "    sorted.sort_by(|a, b| kotlin::compare(a, b));\n",
        to: "",
        what: "the oldest let go by the order found, not by name",
    },
    Mutant {
        lane: "backup-paths",
        file: BACKUP,
        from: "Some(_) if last_at.is_none_or(|at| now - at >= WEEK)",
        to: "Some(_) if last_at.is_none_or(|at| now - at > WEEK)",
        what: "a week to the millisecond not yet a week",
    },
    Mutant {
        lane: "backup-paths",
        file: BACKUP,
        from: "ignore_unknown_keys: true, encode_defaults: true, explicit_nulls: false,",
        to: "ignore_unknown_keys: true, encode_defaults: true, explicit_nulls: true,",
        what: "a backup's nulls written",
    },
    Mutant {
        lane: "backup-paths",
        file: STORE_BACKUP,
        from: "                    other.entries.retain(|e| !owned.contains(&e.deck_id));\n",
        to: "",
        what: "a deck left in two webs",
    },
    Mutant {
        lane: "stored-docs",
        file: BAN_STORE,
        from: "    coerce_input_values: true,\n    ..crate::kotlinx::Config::DEFAULT\n};",
        to: "    coerce_input_values: false,\n    ..crate::kotlinx::Config::DEFAULT\n};",
        what: "the banlist cache refused for a null where a default stands",
    },
    Mutant {
        lane: "stored-docs",
        file: REGIONS,
        from: "Some(RegionDoc { version: stored.version,",
        to: "Some(RegionDoc { version: 1,",
        what: "a later version of the regions' file written down as the first",
    },
    Mutant {
        lane: "stored-docs",
        file: DOCUMENTS,
        from: "pub fn classic_ui(stored: Option<&str>) -> Read<UiPreferences> {\n    read_or(stored, &PREFERENCES,",
        to: "pub fn classic_ui(stored: Option<&str>) -> Read<UiPreferences> {\n    read_or(stored, &Config::DEFAULT,",
        what: "the classic settings refused for a key they do not know",
    },
    Mutant {
        lane: "stored-schema",
        file: GENERATED,
        from: r#""tier" => pub tier: i32 = 1,"#,
        to: r#""tier" => pub tier: i32 = 2,"#,
        what: "an event of another tier when none is said",
    },
    Mutant {
        lane: "stored-schema",
        file: GENERATED,
        from: r#""scale" => pub scale: f32 = 1.0_f32,"#,
        to: r#""scale" => pub scale: f32 = 1.25_f32,"#,
        what: "another default scale",
    },
    Mutant {
        lane: "stored-docs",
        file: SANITISE,
        from: "coerce(self.speech_rate, 0.5, 2.0)",
        to: "coerce(self.speech_rate, 0.5, 2.5)",
        what: "Ai's speech let past twice as fast",
    },
    Mutant {
        lane: "stored-docs",
        file: SANITISE,
        from: "let keep = once.len().saturating_sub(3);",
        to: "let keep = once.len().saturating_sub(2);",
        what: "two covers kept, not three",
    },
    Mutant {
        lane: "stored-docs",
        file: "crates/neue-core/src/operator/operator_door.rs",
        from: "let h = kotlin::lowercase(bare.split('/').next().unwrap_or_default());",
        to: "let h = bare.split('/').next().unwrap_or_default().to_string();",
        what: "the operator's host name kept in its own case",
    },
    Mutant {
        lane: "stored-docs",
        file: SANITISE,
        from: "if !out.merges && !out.distils { Self { merges: true, ..out } } else { out }",
        to: "if !out.merges && !out.distils { Self { distils: true, ..out } } else { out }",
        what: "a sleep that does nothing made to distil, not to merge",
    },
    Mutant {
        lane: "stored-docs",
        file: SANITISE,
        from: "uses: self.uses.max(0),",
        to: "uses: self.uses,",
        what: "a count of uses below nothing kept",
    },
    Mutant {
        lane: "stored-docs",
        file: DOCUMENTS,
        from: "const PREFERENCES: Config = Config { ignore_unknown_keys: true,",
        to: "const PREFERENCES: Config = Config { ignore_unknown_keys: false,",
        what: "the settings refused for a key a newer build wrote",
    },
    Mutant {
        lane: "stored-docs",
        file: DOCUMENTS,
        from: "    is_lenient: true,\n    coerce_input_values: true,",
        to: "    is_lenient: true,\n    coerce_input_values: false,",
        what: "Prep's null where a default stands refusing the document",
    },
    Mutant {
        lane: "stored-docs",
        file: DOCUMENTS,
        from: "const RECORD: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };",
        to: "const RECORD: Config = Config { ignore_unknown_keys: true, encode_defaults: true, ..Config::DEFAULT };",
        what: "the pool's record written with its defaults",
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LANES;

    #[test]
    fn every_lane_names_wrong_ports_it_must_catch() {
        for lane in LANES {
            let count = all().filter(|mutant| mutant.lane == lane.name).count();
            assert!(
                count >= 2,
                "lane {} lists {count} wrong ports: a lane says what it was written to refuse",
                lane.name
            );
        }
        for mutant in all() {
            assert!(LANES.iter().any(|lane| lane.name == mutant.lane), "{}: no such lane", mutant.lane);
            assert_ne!(mutant.from, mutant.to, "{}", mutant.what);
        }
    }
}
