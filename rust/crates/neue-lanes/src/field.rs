//! R7.2b's lanes, the field from tournament results, in the shapes `ParityField.kt` wrote Kotlin's answers: `field-lists`,
//! `field-store` and `field-strategies`; and R7.4b's `strategy-ratios`. A double is its raw bits in hexadecimal, and one that
//! a logarithm or a power had a part in is held within [`NEAR`].

use neue_core::ai::meta::field_builder;
use neue_core::ai::meta::field_legality;
use neue_core::ai::meta::field_profile::{self, CardCopies, Opens};
use neue_core::ai::meta::field_shares;
use neue_core::ai::meta::field_store::{self, FieldSnapshot};
use neue_core::ai::meta::strategy_ratios::{self, CardRatio, StrategyRatios};
use neue_core::model::card::{BanStatus, Card, CardId};
use neue_core::model::deck::{Deck, DeckSection};
use neue_core::remote::player_pages::{self, PlayerCareer, PlayerResult, TournamentPlayer};
use neue_core::remote::tournament_decks::{self, DeckFormat, TournamentDeck};
use neue_core::search::card_index::CardIndex;
use neue_parity::{Within, near};
use serde_json::{Value, json};

use crate::input::{field, flag, text};

/// The tolerance of every number weighed by a list's result: R4's.
const NEAR: Within = Within { relative: 1e-9, absolute: 1e-12 };

fn list<'a>(input: &'a Value, key: &str) -> &'a [Value] {
    field(input, key).as_array().unwrap_or_else(|| panic!("{key:?} is not a list: {input}"))
}

fn said<'a>(input: &'a Value, key: &str) -> Vec<Option<&'a str>> {
    list(input, key).iter().map(Value::as_str).collect()
}

fn whole(v: &Value) -> i32 {
    v.as_i64().and_then(|n| i32::try_from(n).ok()).unwrap_or_else(|| panic!("{v} is not an Int"))
}

fn bits(x: f64) -> String {
    format!("{:016x}", x.to_bits())
}

fn cards(ids: &[CardId]) -> String {
    ids.iter().map(|id| id.0.to_string()).collect::<Vec<_>>().join(" ")
}

pub(crate) fn ids(words: &str) -> Vec<CardId> {
    words.split(' ').filter(|w| !w.is_empty()).map(|w| CardId(w.parse().expect("a card"))).collect()
}

/// Every field of a list, in their order.
fn written(d: &TournamentDeck) -> Value {
    json!([
        d.number.to_string(),
        d.name,
        d.event,
        d.placement,
        d.players.map(|n| n.to_string()),
        d.pilot,
        d.format.name(),
        d.days_ago.to_string(),
        d.tier.to_string(),
        cards(&d.deck.main),
        cards(&d.deck.extra),
        cards(&d.deck.side),
        d.url,
        d.date,
        d.day,
    ])
}

fn deck(v: &Value) -> TournamentDeck {
    let word = |i: usize| v[i].as_str().map(String::from);
    let words = |i: usize| word(i).expect("a word");
    let number = |i: usize| words(i).parse::<i32>().expect("a number");
    TournamentDeck {
        number: number(0),
        name: words(1),
        event: words(2),
        placement: words(3),
        players: word(4).map(|n| n.parse().expect("a number")),
        pilot: word(5),
        format: DeckFormat::ENTRIES.into_iter().find(|f| f.name() == words(6)).expect("a format"),
        days_ago: number(7),
        tier: number(8),
        deck: Deck { main: ids(&words(9)), extra: ids(&words(10)), side: ids(&words(11)) },
        url: words(12),
        date: word(13),
        day: word(14),
    }
}

fn decks(input: &Value) -> Vec<TournamentDeck> {
    decks_at(input, "decks")
}

/// The lists under `key`.
pub(crate) fn decks_at(input: &Value, key: &str) -> Vec<TournamentDeck> {
    list(input, key).iter().map(deck).collect()
}

/// `field-lists`: `TournamentDecks`.
pub fn field_lists(input: &Value) -> Value {
    let each = |of: &dyn Fn(Option<&str>) -> Value| -> Value { said(input, "said").into_iter().map(of).collect() };
    match text(input, "op") {
        "parse" => {
            let read = |body: Option<&str>| match tournament_decks::parse(body.expect("a body"), 3) {
                Ok(all) => all.iter().map(written).collect(),
                Err(why) => json!({ "throws": why }),
            };
            said(input, "bodies").into_iter().map(read).collect()
        }
        "dates" => each(&|s| json!(tournament_decks::event_date(s))),
        "days" => each(&|s| json!(tournament_decks::event_day(s))),
        "ages" => each(&|s| json!(tournament_decks::days_ago(s).to_string())),
        "places" => each(&|s| json!(bits(tournament_decks::placement_weight(s.expect("a place"))))),
        "sizes" => each(&|s| near(tournament_decks::size_weight(s.map(|n| n.parse().expect("a number"))), NEAR)),
        other => panic!("no op {other:?}"),
    }
}

/// `player-pages`: `PlayerPages`.
pub fn player_pages(input: &Value) -> Value {
    let players = |all: Vec<TournamentPlayer>| -> Value {
        all.into_iter().map(|p| json!([p.name, p.country, p.last_seen, p.path])).collect()
    };
    let career = |c: PlayerCareer| {
        let result = |r: PlayerResult| {
            json!([r.date, r.placement, r.event, r.archetypes, r.deck_number.map(|n| n.to_string()), r.url])
        };
        json!([c.name, c.country, c.tally, c.results.into_iter().map(result).collect::<Vec<_>>()])
    };
    let one = |page: &Value| {
        let (html, landed) = (page[0].as_str().expect("a page"), page[1].as_str().expect("an address"));
        let read = match player_pages::read_career(html, landed) {
            Ok(read) => read.map_or(Value::Null, career),
            Err(why) => json!({ "throws": why.message() }),
        };
        let deck = match player_pages::read_deck(html, landed, 7) {
            Ok(read) => read.as_ref().map_or(Value::Null, written),
            Err(why) => json!({ "throws": why.message() }),
        };
        let nobody = [player_pages::no_matches(html), player_pages::not_found(html, landed)];
        json!([players(player_pages::search(html)), read, deck, nobody])
    };
    match text(input, "op") {
        "pages" => list(input, "pages").iter().map(one).collect(),
        "names" => list(input, "names")
            .iter()
            .map(|pair| {
                let (query, name) = (pair[0].as_str().expect("words"), pair[1].as_str());
                json!([
                    player_pages::names(query, name),
                    player_pages::fold(query),
                    player_pages::player_path(query),
                    player_pages::encode_word(query),
                    player_pages::absolute(query),
                ])
            })
            .collect(),
        other => panic!("no op {other:?}"),
    }
}

// -- strategies ---------------------------------------------------------------------------------------------------

/// The made-up pool of `ParityField.POOL`.
pub(crate) fn pool() -> Vec<Card> {
    let one = |n: i32| {
        let text = match n % 9 {
            0 => "(Quick Effect): You can discard this card; negate that effect.",
            4 => "When a card is activated: You can negate the activation, and if you do, destroy it.",
            _ => "A made-up card. It does nothing.",
        };
        let fusion = (41..=50).contains(&n);
        Card {
            id: CardId(n),
            name: format!("Card {n}"),
            type_name: if fusion { "Fusion Monster" } else { "Effect Monster" }.to_string(),
            frame_type: if fusion { "fusion" } else { "effect" }.to_string(),
            description: text.to_string(),
            tcg_ban_status: match n {
                7 => BanStatus::Forbidden,
                8 => BanStatus::Limited,
                9 => BanStatus::SemiLimited,
                _ => BanStatus::Unlimited,
            },
            ocg_ban_status: if n == 12 { BanStatus::Forbidden } else { BanStatus::Unlimited },
            alternate_ids: if n <= 5 { vec![CardId(1000 + n)] } else { Vec::new() },
            ..Card::default()
        }
    };
    (1..=60).map(one).collect()
}

fn copies(of: &[CardCopies]) -> Value {
    of.iter().map(|c| json!([c.card.0.to_string(), near(c.share, NEAR), near(c.mean, NEAR)])).collect()
}

fn opens(o: Opens) -> Value {
    json!([o.one5, o.two5, o.one6, o.two6].map(|x| near(x, NEAR)))
}

fn numbers(decks: &[TournamentDeck]) -> String {
    decks.iter().map(|d| d.number.to_string()).collect::<Vec<_>>().join(" ")
}

/// `field-strategies`: `FieldBuilder`, `FieldShares.weigher`, `FieldLegality.check` and `FieldProfiles`.
pub fn field_strategies(input: &Value) -> Value {
    let index = CardIndex::build(pool());
    match text(input, "op") {
        "pool" => {
            let status = |s: BanStatus| match s {
                BanStatus::Forbidden => "FORBIDDEN",
                BanStatus::Limited => "LIMITED",
                BanStatus::SemiLimited => "SEMI_LIMITED",
                BanStatus::Unlimited => "UNLIMITED",
            };
            let said = |c: Card| {
                let (tcg, ocg) = (status(c.tcg_ban_status), status(c.ocg_ban_status));
                let (id, words) = (c.id.0, cards(&c.alternate_ids));
                let (kind, frame, text) = (c.type_name, c.frame_type, c.description);
                json!(format!("{id}~{}~{kind}~{frame}~{text}~{tcg}~{ocg}~{words}", c.name))
            };
            pool().into_iter().map(said).collect()
        }
        "build" => {
            let decks = decks(input);
            let known = flag(input, "known");
            let find = |id: CardId| if known { index.by_id(id) } else { None };
            let budget = field_shares::budget(&decks);
            let weigh = |d: &TournamentDeck| if flag(input, "budget") { budget(d) } else { d.weight() };
            let top = usize::try_from(whole(field(input, "top"))).expect("a few");
            let clusters = field_builder::build(&decks, top, &find, &weigh);
            let profile = field_profile::of(&clusters, &find, &weigh);
            let cluster = |c: &field_builder::FieldCluster| {
                json!([
                    c.name,
                    c.share.to_string(),
                    numbers(&c.decks),
                    c.representative.number.to_string(),
                    cards(&c.core)
                ])
            };
            let strategy = |s: &field_profile::StrategyProfile| {
                let head = json!([s.name, s.share.to_string(), s.lists.to_string()]);
                json!([head, opens(s.opens), copies(&s.hand_traps), copies(&s.negates), copies(&s.side)])
            };
            json!({
                "weights": decks.iter().map(|d| near(weigh(d), NEAR)).collect::<Vec<_>>(),
                "clusters": clusters.iter().map(cluster).collect::<Vec<_>>(),
                "profiles": profile.strategies.iter().map(strategy).collect::<Vec<_>>(),
                "field": opens(profile.field),
                "interaction": copies(&profile.interaction()),
                "sided": copies(&profile.sided()),
            })
        }
        "legal" => {
            let decks = decks(input);
            let game = DeckFormat::ENTRIES.into_iter().find(|f| f.name() == text(input, "format"));
            assert_eq!(field_legality::format_of(DeckFormat::Genesys), None, "a game with no list");
            let format = field_legality::format_of(game.expect("a game")).expect("a list");
            let (kept, dropped) = field_legality::check(&decks, &|id| index.by_id(id), format);
            let left = dropped.iter().map(|d| format!("{} {} {} {}", decks[d.at].number, d.card.0, d.copies, d.limit));
            json!({ "kept": numbers(&kept), "dropped": left.collect::<Vec<_>>() })
        }
        other => panic!("no op {other:?}"),
    }
}

/// `strategy-ratios`: `StrategyRatios`.
pub fn strategy_ratios(input: &Value) -> Value {
    let index = CardIndex::build(pool());
    let known = flag(input, "known");
    let find = |id: CardId| if known { index.by_id(id) } else { None };
    let deck = |v: &Value| {
        let part = |at: usize| ids(v[at].as_str().expect("cards"));
        Deck { main: part(0), extra: part(1), side: part(2) }
    };
    let decks = decks(input);
    match text(input, "op") {
        "ratios" => {
            let yours = Some(field(input, "yours")).filter(|v| !v.is_null()).map(deck);
            let weigh = |d: &TournamentDeck| if flag(input, "none") { -1.0 } else { d.weight() };
            let r = StrategyRatios::of("Made-up", &decks, yours.as_ref(), &find, &weigh);
            let section = |s: DeckSection| match s {
                DeckSection::Main => "MAIN",
                DeckSection::Extra => "EXTRA",
                DeckSection::Side => "SIDE",
            };
            let row = |c: &CardRatio| {
                let line = strategy_ratios::line(c, r.lists);
                let said = format!("{} {} {} {} {line}", section(c.section), c.card.0, c.mode, c.yours);
                json!([said, near(c.share, NEAR), near(c.mean, NEAR)])
            };
            let named = |c: &CardRatio| format!("{} {}", section(c.section), c.card.0);
            let most = r.consensus();
            json!({
                "rows": r.rows.iter().map(row).collect::<Vec<_>>(),
                "missing": r.missing().map(named).collect::<Vec<_>>(),
                "counts": r.counts().map(named).collect::<Vec<_>>(),
                "techs": r.techs().map(named).collect::<Vec<_>>(),
                "consensus": [cards(&most.main), cards(&most.extra), cards(&most.side)],
                "row": r.row(CardId(1), DeckSection::Side).map(|c| format!("{} {}", c.mode, c.yours)),
            })
        }
        "closest" => {
            let clusters = field_builder::build(&decks, 12, &find, &|d| d.weight());
            let most = |v: &Value| {
                strategy_ratios::closest(&clusters, &deck(v), &find).map_or(Value::Null, |(c, alike)| {
                    let at = clusters.iter().position(|x| std::ptr::eq(x, c)).expect("one of them");
                    json!([at, near(alike, NEAR)])
                })
            };
            list(input, "asked").iter().map(most).collect()
        }
        other => panic!("no op {other:?}"),
    }
}

// -- the store ----------------------------------------------------------------------------------------------------

/// `field-store`: `FieldSnapshot`, `StoredList` and `FieldArchive`'s names.
pub fn field_store(input: &Value) -> Value {
    let encoded = |s: &FieldSnapshot| field_store::encode(s).expect("no float in it");
    let back = |s: &FieldSnapshot| s.decks().iter().map(written).collect::<Vec<_>>();
    match text(input, "op") {
        "keep" => {
            let decks = decks(input);
            let at = field(input, "at").as_i64().expect("a moment");
            let format = DeckFormat::ENTRIES.into_iter().find(|f| f.name() == text(input, "format"));
            let s = FieldSnapshot::of(at, format.expect("a format"), 2, 45, &decks);
            json!({
                "text": encoded(&s),
                "name": s.archived_as(),
                "whole": encoded(&s.whole(&decks[2..])),
                "back": back(&s),
            })
        }
        "read" => {
            let read = |t: Option<&str>| {
                field_store::decode(t.expect("a text"))
                    .map_or(Value::Null, |s| json!({ "text": encoded(&s), "name": s.archived_as(), "decks": back(&s) }))
            };
            said(input, "texts").into_iter().map(read).collect()
        }
        other => panic!("no op {other:?}"),
    }
}
