//! `:core`'s tests of the World's instruments and of the tables its scripts play, transcribed whole: `InstrumentsTest`,
//! `InstrumentsRedTeamTest` and `ScriptTableTest`. The cards are made up, where Kotlin's tests name real ones, and each
//! has what the test needs of it: a search by properties, a name with an "and" in it, a name that starts with a number.
#![allow(clippy::float_cmp)] // Kotlin's tests ask for the same number.

use neue_core::ai::text::chat_markdown;
use neue_core::board::board_card::CardPosition;
use neue_core::duel::action::{DuelAction, Move, Pile, Place, Zone};
use neue_core::duel::ai::brief;
use neue_core::duel::fork::{DuelFork, Source};
use neue_core::duel::log::{DuelCodec, DuelGame, DuelHeader, SeatSetup};
use neue_core::duel::state::{DuelState, PileKind, ZoneKind};
use neue_core::duel::view::DuelSight;
use neue_core::json::{self, Element, Object};
use neue_core::model::card::{Attribute, Card, CardId};
use neue_core::model::deck::{Deck, DeckEntry};
use neue_core::stored::generated::TestGame;
use neue_core::world::goals::{self, Clause, NO_MAX};
use neue_core::world::instruments::{self, Answer};
use neue_core::world::world::BoardKind;
use neue_core::world::world_api::{Limits, SCRIPTED, Unanswered, WorldApi, WorldHost};
use neue_core::world::world_graph::WorldGraph;
use neue_core::world::world_prelude;
use neue_core::world::world_show::WorldChart;

/// A passcode of the made-up cards: `n` of this file's.
const fn code(n: i32) -> i32 {
    900_000_000 + n
}

fn card(n: i32, name: &str, type_name: &str, frame: &str, text: &str) -> Card {
    Card {
        id: CardId(code(n)),
        name: name.to_string(),
        type_name: type_name.to_string(),
        frame_type: frame.to_string(),
        description: text.to_string(),
        atk: Some(1000),
        ..Card::default()
    }
}

fn copies(list: &[(i32, usize)]) -> Vec<CardId> {
    list.iter().flat_map(|(n, of)| vec![CardId(code(*n)); *of]).collect()
}

fn entry(id: &str, name: &str, main: Vec<CardId>, extra: Vec<CardId>) -> DeckEntry {
    DeckEntry {
        id: id.to_string(),
        name: name.to_string(),
        deck: Deck { main, extra, ..Deck::default() },
        created_at: 0,
        updated_at: 0,
        notes: String::new(),
    }
}

type Groups = Vec<(String, Vec<i32>)>;

fn groups(all: &[(&str, &[i32])]) -> Groups {
    all.iter().map(|(name, of)| ((*name).to_string(), of.iter().map(|n| code(*n)).collect())).collect()
}

/// `WorldHost` as the tests make one: some cards, some decks with the first of them open, its groups and its games.
struct Desk {
    cards: Vec<Card>,
    decks: Vec<DeckEntry>,
    groups: Groups,
    games: Vec<TestGame>,
    live: Option<Source>,
}

impl WorldHost for Desk {
    fn card_by_id(&self, id: i32) -> Option<&Card> {
        self.cards.iter().find(|c| c.id.0 == id)
    }

    fn card_named(&self, name: &str) -> Option<&Card> {
        self.cards.iter().find(|c| c.name.eq_ignore_ascii_case(name))
    }

    fn search(&self, _query: &str, _limit: i32) -> Vec<&Card> {
        Vec::new()
    }

    fn deck(&self, id: Option<&str>) -> Option<DeckEntry> {
        self.decks.iter().find(|d| id.is_none_or(|id| d.id == id)).cloned()
    }

    fn decks(&self) -> Vec<DeckEntry> {
        self.decks.clone()
    }

    fn groups(&self, _deck: &str) -> Groups {
        self.groups.clone()
    }

    fn games(&self) -> Vec<TestGame> {
        self.games.clone()
    }

    fn now(&self) -> i64 {
        1_000
    }

    fn live_duel(&self) -> Option<Source> {
        self.live.clone()
    }
}

fn game(id: &str, deck: &str, opponent: &str, turn: &str, result: &str) -> TestGame {
    let name = opponent.to_uppercase();
    let text = format!(
        r#"{{"id":"{id}","at":0,"deckId":"{deck}","opponent":"{opponent}","opponentName":"{name}","turn":"{turn}","result":"{result}"}}"#
    );
    neue_core::kotlinx::decode(&text, &DuelCodec::JSON).expect("a game")
}

fn args(text: &str) -> Object {
    json::parse(text).expect("json").as_object().expect("an object").clone()
}

fn run(name: &str, text: &str, host: &Desk) -> Answer {
    instruments::run(name, &args(text), host).expect("an answer")
}

fn refused(name: &str, text: &str, host: &Desk) -> String {
    instruments::run(name, &args(text), host).expect_err("no answer")
}

fn of<'a>(e: &'a Element, key: &str) -> &'a Element {
    e.as_object().expect("an object").get(key).unwrap_or_else(|| panic!("no {key} in {e:?}"))
}

fn list(e: &Element) -> &[Element] {
    match e {
        Element::Array(all) => all,
        other => panic!("no list: {other:?}"),
    }
}

fn said(e: &Element) -> &str {
    e.content().expect("a word")
}

fn num(e: &Element) -> f64 {
    said(e).parse().expect("a number")
}

fn numbers(e: &Element) -> Vec<f64> {
    list(e).iter().map(num).collect()
}

fn rows(a: &Answer) -> &[Element] {
    list(of(&a.answer, "rows"))
}

fn exact_first(a: &Answer, row: usize) -> f64 {
    num(of(&rows(a)[row], "exactFirst"))
}

/// The web's links: from, to and why.
fn edges(a: &Answer) -> Vec<Vec<String>> {
    list(of(&a.answer, "edges")).iter().map(|e| list(e).iter().map(|x| said(x).to_string()).collect()).collect()
}

fn close(a: f64, b: f64, within: f64) {
    assert!((a - b).abs() < within, "{a} is not {b}");
}

fn says(a: &Answer, all: &[&str]) {
    let one = a.lines.iter().any(|l| all.iter().all(|w| l.contains(w)));
    assert!(one, "{all:?}: {:?}", a.lines);
}

fn choose(n: i32, k: i32) -> f64 {
    if k < 0 || k > n { 0.0 } else { (1..=k).fold(1.0, |a, i| a * f64::from(n - k + i) / f64::from(i)) }
}

/// The chance of at least one of `k` cards in a hand of five from `n`.
fn at_least_one(n: i32, k: i32) -> f64 {
    1.0 - choose(n - k, 5) / choose(n, 5)
}

// ---- InstrumentsTest: the instruments are only worth having if they are right, so each is checked against arithmetic
// done another way. ----

const SEARCH: &str =
    "If this card is Normal or Special Summoned: You can add 1 Level 1 FIRE monster from your Deck to your hand.";
const SUMMON: &str = "You can Special Summon 1 \"Ember\" monster from your hand or GY.";
const DISCARD: &str = "Discard this card; negate that effect.";
const FROST: &str = "Quiet Frost & Gentle Dawn";

fn studied() -> Desk {
    let effect = "Effect Monster";
    let with = |c: Card, level, atk| Card { level: Some(level), atk: Some(atk), ..c };
    let spell = |n, name, text| Card { atk: None, ..card(n, name, "Spell Card", "spell", text) };
    let cards = vec![
        with(card(1, "Ember Cub", effect, "effect", SEARCH), 1, 800),
        with(card(2, "Ember Elk", effect, "effect", SUMMON), 1, 1200),
        with(card(3, "Brick", "Normal Monster", "normal", ""), 8, 3000),
        with(card(4, FROST, "Tuner Effect Monster", "effect", DISCARD), 3, 0),
        spell(5, "Old Kindling - Ember", "Add 1 \"Ember Cub\" from your Deck to your hand."),
        spell(6, "Filler", ""),
        Card { atk: None, link_value: Some(2), ..card(7, "Fen Gate", "Link Effect Monster", "effect_link", "") },
    ];
    let main = copies(&[(1, 3), (2, 3), (3, 3), (4, 3), (5, 3), (6, 25)]);
    let second = TestGame { game: 2, ..game("bsecondwin2", "d1", "b", "SECOND", "W") };
    Desk {
        cards,
        decks: vec![entry("d1", "Ember", main, copies(&[(7, 1)]))],
        groups: groups(&[("Starters", &[1, 2, 5]), ("Hand traps", &[4]), ("Bricks", &[3])]),
        games: vec![
            game("1", "d1", "a", "FIRST", "W"),
            game("2", "d1", "a", "FIRST", "W"),
            game("3", "d1", "a", "SECOND", "L"),
            second,
        ],
        live: None,
    }
}

fn clause(word: &str, min: i32, max: i32) -> Clause {
    Clause { word: word.to_string(), min, max }
}

#[test]
fn conditions_read() {
    let all = |text: &str| {
        let mut any = goals::parse(text).expect("a goal").any;
        assert_eq!(any.len(), 1);
        any.remove(0)
    };
    let two = [clause("Starters", 1, NO_MAX), clause("Hand traps", 1, NO_MAX)];
    assert_eq!(all("Starters>=1 & Hand traps>=1"), two);
    assert_eq!(all("Bricks < 2"), [clause("Bricks", 0, 1)]);
    // A name with an & in it stays one name, quoted or not: a clause only ends at its number.
    let quoted = all(&format!("\"{FROST}\"=1 and Bricks<=0"));
    assert_eq!(quoted, [clause(FROST, 1, 1), clause("Bricks", 0, 0)]);
    assert_eq!(all(&format!("{FROST}>=1")), [clause(FROST, 1, NO_MAX)]);
    // Or: either alternative will do.
    assert_eq!(goals::parse("Starters>=1 | Extenders>=2").expect("a goal").any.len(), 2);
    assert!(goals::parse("Starters").is_err());
}

#[test]
fn openings_agrees_with_the_hypergeometric_and_its_own_simulation() {
    let ask = r#"{"conditions":["Starters>=1","Starters>=1 & Hand traps>=1"],"trials":40000}"#;
    let r = run("openings", ask, &studied());
    // 9 starters in 40, five cards: 1 - C(31,5)/C(40,5).
    close(exact_first(&r, 0), 1.0 - 169_911.0 / 658_008.0, 1e-9);
    for row in rows(&r) {
        let n = |key: &str| num(of(row, key));
        close(n("exactFirst"), n("simFirst"), 0.01);
        close(n("exactSecond"), n("simSecond"), 0.01);
        assert!(n("exactSecond") > n("exactFirst"));
        assert_eq!(said(of(row, "check")), "true", "{row:?}");
    }
    assert_eq!(r.boards[0].kind, BoardKind::Stat);
    for k in [BoardKind::Table, BoardKind::Chart, BoardKind::Cards] {
        assert!(r.boards.iter().any(|b| b.kind == k), "{k:?}");
    }
    charts_read(&r);
}

fn charts_read(r: &Answer) {
    for b in r.boards.iter().filter(|b| b.kind == BoardKind::Chart) {
        assert!(WorldChart::parse(&b.payload).is_ok(), "{}", b.title);
    }
}

const OVERLAP: &str = r#"{"Embers":["Ember Cub","Ember Elk"],"Cub":["Ember Cub"]}"#;

#[test]
fn overlapping_sets_are_counted_exactly() {
    let ask = format!(r#"{{"conditions":["Embers>=1 & Cub>=1"],"groups":{OVERLAP}}}"#);
    let r = run("openings", &ask, &studied());
    // The Cub is inside Embers: the condition is the chance of at least one Cub, 1 - C(37,5)/C(40,5), counted exactly.
    assert_eq!(rows(&r).len(), 1);
    close(exact_first(&r, 0), 1.0 - 435_897.0 / 658_008.0, 1e-12);
}

#[test]
fn the_same_seed_gives_the_same_study() {
    let ask = || run("openings", r#"{"conditions":["Bricks>=1"],"seed":9}"#, &studied());
    let (a, b) = (ask(), ask());
    assert_eq!(a.answer, b.answer);
    assert_eq!(a.boards, b.boards);
}

#[test]
fn ratios_rise_with_copies() {
    let first = |ask: &str| numbers(of(&run("ratios", ask, &studied()).answer, "first"));
    let copies = first(r#"{"condition":"Starters>=1","card":"Ember Cub"}"#);
    assert_eq!(copies.len(), 4);
    assert!(copies.windows(2).all(|p| p[1] > p[0]), "{copies:?}");
    let grow = first(r#"{"condition":"Starters>=1","grow":3}"#);
    assert!(grow.windows(2).all(|p| p[1] < p[0]), "{grow:?}");
}

#[test]
fn the_card_web_reads_who_names_whom() {
    let r = run("card_web", "{}", &studied());
    let all = edges(&r);
    let link = |from: &str, to: &str, how: &str| all.iter().any(|e| e[0] == from && e[1] == to && e[2].contains(how));
    assert!(link("Old Kindling - Ember", "Ember Cub", "searches"), "{all:?}");
    assert!(link("Ember Elk", "Ember Cub", "summons"), "{all:?}");
    // An archetype named in quotes reaches every card of it but the card itself.
    assert!(all.iter().all(|e| e[0] != e[1]));
    let graphs: Vec<_> = r.boards.iter().filter(|b| b.kind == BoardKind::Graph).collect();
    assert_eq!(graphs.len(), 1);
    assert!(WorldGraph::parse(&graphs[0].payload).is_ok());
}

#[test]
fn composition_and_matchups_draw_what_they_count() {
    let c = run("composition", "{}", &studied());
    // Monsters and spells; no traps.
    assert_eq!(of(&c.answer, "kinds").as_object().expect("an object").entries().count(), 2);
    charts_read(&c);
    let m = run("matchups", "{}", &studied());
    let WorldChart::Heatmap(heat) = WorldChart::parse(&m.boards[0].payload).expect("a chart") else {
        panic!("no heatmap")
    };
    assert_eq!(heat.rows, ["A", "B"]);
    assert_eq!(heat.values[0][4], 66.7);
}

#[test]
fn an_unknown_instrument_or_word_says_why() {
    assert!(instruments::run("telescope", &Object::default(), &studied()).is_err());
    let why = refused("openings", r#"{"conditions":["Dragons>=1"]}"#, &studied());
    assert!(why.contains("neither a group"), "{why}");
}

#[test]
fn a_change_saved_nowhere_is_studied_as_the_deck_and_its_numbers_are_claims() {
    // Out and in, one copy a name: a Brick for a fourth starter.
    let base = run("openings", r#"{"conditions":["Starters>=1"],"trials":2000}"#, &studied());
    let change = r#"{"conditions":["Starters>=1"],"trials":2000,"out":["Brick"],"in":["Ember Cub"]}"#;
    let r = run("openings", change, &studied());
    // 10 starters in 40, five cards: 1 - C(30,5)/C(40,5).
    close(exact_first(&r, 0), 1.0 - 142_506.0 / 658_008.0, 1e-9);
    assert!(exact_first(&r, 0) > exact_first(&base, 0));
    says(&r, &["\u{2212}1 Brick, +1 Ember Cub (saved nowhere)"]);
    let four = format!(r#"{{"conditions":["Starters>=1"],"out":["{FROST}","{FROST}","{FROST}","{FROST}"]}}"#);
    refused("openings", &four, &studied());
    // The claims: each number named by the words beside it, a fraction as a percentage. 24 of them is Kotlin's default.
    let claims = instruments::claims(&r.answer, 24);
    let named = |c: &String| c.contains("Starters>=1 \u{b7} exactFirst: ") && c.ends_with('%');
    assert!(claims.iter().any(named), "{claims:?}");
    assert!(claims.iter().all(|c| !c.ends_with(": -0.03")), "a negative fraction is a percentage too");
    assert_eq!(instruments::claims(&Element::literal("12"), 24), ["value: 12"]);
}

// ---- InstrumentsRedTeamTest: each a fault found in the first instruments, its number checked against arithmetic done
// here. ----

const LOCK: &str = "You cannot Special Summon monsters, except \"Ember\" monsters. In addition to your Normal Summon, you can Normal Summon 1 \"Ember\" monster.";

fn red_cards() -> Vec<Card> {
    let monster = |n, name, text, level, attribute, race: Option<&str>| Card {
        level: Some(level),
        attribute,
        race: race.map(str::to_string),
        ..card(n, name, "Effect Monster", "effect", text)
    };
    let fire = Attribute::Fire;
    vec![
        monster(1, "Ember Cub", SEARCH, 1, fire, Some("Pyro")),
        monster(2, "Ember Elk", SUMMON, 1, fire, Some("Pyro")),
        monster(3, "Brick", "", 8, Attribute::Unknown, None),
        monster(4, FROST, DISCARD, 3, fire, Some("Zombie")),
        monster(5, "Salt and Iron Dragon", "", 8, Attribute::Light, Some("Dragon")),
        card(6, "Filler", "Spell Card", "spell", ""),
        card(7, "Fen Gate", "Link Effect Monster", "effect_link", ""),
        monster(8, "7 Striped Fish", "", 4, Attribute::Water, Some("Fish")),
        card(9, "Lockdown", "Spell Card", "spell", LOCK),
    ]
}

/// The open deck has an id of its own.
const OPEN: &str = "abc123";

/// 3 Cubs, 3 Elks, 3 Bricks, 3 Frosts, 1 Dragon and 27 Fillers: forty.
const FORTY: [(i32, usize); 6] = [(1, 3), (2, 3), (3, 3), (4, 3), (5, 1), (6, 27)];

fn red_groups() -> Groups {
    groups(&[("Starters", &[1, 2]), ("Hand traps", &[4]), ("Bricks", &[3])])
}

fn red(main: &[(i32, usize)], groups: Groups, games: Vec<TestGame>) -> Desk {
    let extra = if main == FORTY { copies(&[(7, 1)]) } else { Vec::new() };
    let decks = vec![entry(OPEN, "Ember", copies(main), extra)];
    Desk { cards: red_cards(), decks, groups, games, live: None }
}

fn red_host() -> Desk {
    red(&FORTY, red_groups(), Vec::new())
}

#[test]
fn r1_open_reaches_the_open_deck() {
    let r = run("openings", r#"{"deck":"open","conditions":["Starters>=1"]}"#, &red_host());
    close(exact_first(&r, 0), at_least_one(40, 6), 1e-12);
}

#[test]
fn r2_a_card_sweep_keeps_the_deck_size() {
    let r = run("ratios", r#"{"condition":"Starters>=1","card":"Ember Cub"}"#, &red_host());
    let first = numbers(of(&r.answer, "first"));
    // No Cub is 3 starters in forty (a card outside the condition takes each place), not 3 in 37.
    close(first[0], at_least_one(40, 3), 1e-9);
    close(first[3], at_least_one(40, 6), 1e-9);
}

#[test]
fn r3_a_group_sweep_counts_the_group() {
    let ask = r#"{"condition":"Hand traps>=1","group":"Hand traps","from":3,"to":9}"#;
    let first = numbers(of(&run("ratios", ask, &red_host()).answer, "first"));
    assert_eq!(first.len(), 7);
    for (n, p) in (3..=9).zip(first) {
        close(p, at_least_one(40, n), 1e-9);
    }
}

#[test]
fn r4_names_with_and_or_ampersand_are_one_name() {
    let ask = format!(r#"{{"conditions":["{FROST}>=1","Salt and Iron Dragon>=1"]}}"#);
    let r = run("openings", &ask, &red_host());
    close(exact_first(&r, 0), at_least_one(40, 3), 1e-12);
    close(exact_first(&r, 1), at_least_one(40, 1), 1e-12);
    // And the default conditions, read off group names holding an &.
    let host = red(&FORTY, groups(&[("Search & Extenders", &[1, 2])]), Vec::new());
    close(exact_first(&run("openings", "{}", &host), 0), at_least_one(40, 6), 1e-12);
}

#[test]
fn r5_less_than_zero_cannot_happen() {
    let r = run("openings", r#"{"conditions":["Bricks<0"]}"#, &red_host());
    assert_eq!(exact_first(&r, 0), 0.0);
}

#[test]
fn r6_given_groups_match_names_whatever_the_case() {
    let ask = |name: &str| format!(r#"{{"conditions":["Traps>=1"],"groups":{{"Traps":["{name}"]}}}}"#);
    let r = run("openings", &ask(&FROST.to_lowercase()), &red_host());
    close(exact_first(&r, 0), at_least_one(40, 3), 1e-12);
    // A name in no section of the deck and not in the pool is an error that says what to do.
    let why = refused("openings", &ask("Quiet Frsot"), &red_host());
    assert!(why.contains("Quiet Frsot"), "{why}");
}

#[test]
fn r7_overlapping_groups_are_exact() {
    let ask = format!(r#"{{"conditions":["Embers>=1 & Cub>=1","Embers>=2 & Cub=0"],"groups":{OVERLAP}}}"#);
    let r = run("openings", &ask, &red_host());
    // The Cub is inside Embers: the first is one Cub or more; the second is two Elks or more and no Cub.
    close(exact_first(&r, 0), at_least_one(40, 3), 1e-12);
    let elks: f64 = (2..=3).map(|k| choose(3, k) * choose(34, 5 - k)).sum();
    close(exact_first(&r, 1), elks / choose(40, 5), 1e-12);
}

#[test]
fn r8_sample_hands_read_back_as_the_cards_dealt() {
    let host = red(&[(8, 40)], Vec::new(), Vec::new());
    let r = run("openings", r#"{"conditions":["7 Striped Fish>=1"]}"#, &host);
    let board = r.boards.iter().find(|b| b.kind == BoardKind::Cards).expect("the hands");
    let names: Vec<String> =
        chat_markdown::card_groups(&board.payload).into_iter().flat_map(|g| g.lines).map(|l| l.name).collect();
    assert!(!names.is_empty() && names.iter().all(|n| n == "7 Striped Fish"), "{names:?}");
}

#[test]
fn r9_boards_are_strict_json() {
    let games = vec![game("1", OPEN, "a", "FIRST", "W"), game("2", OPEN, "b", "SECOND", "L")];
    let r = run("matchups", "{}", &red(&FORTY, red_groups(), games));
    // JSON has no NaN (a script's JSON.parse refuses it): an empty cell is null.
    let mut read = 0;
    for b in &r.boards {
        if matches!(b.kind, BoardKind::Chart | BoardKind::Table | BoardKind::Stat) {
            assert!(!b.payload.contains("NaN"), "{}", b.payload);
            assert!(json::parse_strict(&b.payload).is_ok(), "{}", b.payload);
            read += 1;
        }
    }
    assert!(read > 0);
}

#[test]
fn r10_matchups_are_the_open_decks_by_default() {
    let games = || vec![game("1", OPEN, "a", "FIRST", "W"), game("2", "other-deck", "a", "FIRST", "L")];
    let host = red(&FORTY, red_groups(), games());
    let r = run("matchups", r#"{"deck":"open"}"#, &host);
    says(&r, &["1 game"]);
    assert_eq!(run("matchups", "{}", &host).answer, r.answer);
}

#[test]
fn r11_locks_and_lookalike_words_are_not_links() {
    let lock = red(&[(9, 3), (1, 3), (2, 3), (6, 31)], Vec::new(), Vec::new());
    let all = edges(&run("card_web", "{}", &lock));
    let from_lock: Vec<_> = all.iter().filter(|e| e[0] == "Lockdown").collect();
    assert!(!from_lock.iter().any(|e| e[2].contains("summons") || e[2].contains("searches")), "{from_lock:?}");
}

#[test]
fn r12_a_search_by_properties_is_a_link() {
    let all = edges(&run("card_web", "{}", &red_host()));
    let from_cub = |to: &str| all.iter().find(|e| e[0] == "Ember Cub" && e[1] == to);
    // The Cub adds "1 Level 1 FIRE monster": the Elk is one (the Cub is too, but a card never links to itself).
    assert!(from_cub("Ember Elk").is_some_and(|e| e[2].contains("searches")), "{all:?}");
    // The Frost is FIRE but Level 3: no link.
    assert!(from_cub(FROST).is_none(), "{all:?}");
}

#[test]
fn r13_composition_counts_what_it_cannot_read() {
    let unknown = red(&[(1, 3), (2, 3), (3, 3), (4, 3), (5, 1), (6, 26), (999, 1)], red_groups(), Vec::new());
    let r = run("composition", "{}", &unknown);
    assert_eq!(said(of(&r.answer, "unresolved")), "1");
    says(&r, &["1 card", "unknown"]);
}

#[test]
fn r14_an_extra_deck_card_is_not_swept_into_the_main() {
    let why = refused("ratios", r#"{"condition":"Starters>=1","card":"Fen Gate"}"#, &red_host());
    assert!(why.contains("Extra Deck"), "{why}");
}

#[test]
fn r15_an_empty_group_is_said() {
    let ask = r#"{"conditions":["Links>=1"],"groups":{"Links":["Fen Gate"]}}"#;
    says(&run("openings", ask, &red_host()), &["Links", "no Main Deck card"]);
}

#[test]
fn r16_clamped_trials_are_said() {
    let r = run("openings", r#"{"conditions":["Starters>=1"],"trials":50000000}"#, &red_host());
    says(&r, &["trials", "at most"]);
}

#[test]
fn r17_the_prelude_offers_every_instrument() {
    for name in instruments::names() {
        assert!(world_prelude::JS.contains(&format!("'{name}'")), "{name}");
    }
}

// ---- ScriptTableTest: a script's tables are a sandbox for testing lines, never a game. ----

/// B135: a side plan's cards were first read as a change to the deck.
#[test]
fn a_side_plan_is_taken_out_once_in_every_form_its_help_names() {
    let mut host = red_host();
    host.decks[0].deck.side = copies(&[(9, 3)]);
    let (gone, come) = (host.cards[2].name.clone(), host.cards[8].name.clone());
    let left = |bricks: i32, out: &str, into: &str| {
        let plan = format!(r#"{{"out":{out},"in":{into},"conditions":["Bricks>=1"]}}"#);
        let answer = run("siding", &plan.replace("GONE", &gone).replace("COME", &come), &host);
        let row = &list(&answer.answer)[0];
        close(num(of(row, "beforeFirst")), at_least_one(40, 3), 1e-12);
        close(num(of(row, "afterFirst")), at_least_one(40, bricks), 1e-12);
    };
    left(1, r#"["2 GONE"]"#, r#"["2x COME"]"#);
    left(2, r#"["GONE"]"#, r#"["COME"]"#);
    left(1, r#"["GONE","GONE"]"#, r#"["COME","COME"]"#);
    left(1, r#"{"GONE":2}"#, r#"{"COME":2}"#);
}

/// B136: with several conditions, a failing hand was named by the wrong one's words.
#[test]
fn a_failing_hand_is_named_by_its_own_conditions_words() {
    let host = red_host();
    let bricks = |asked: &str| list(of(&run("openings", asked, &host).answer, "bricks")).to_vec();
    let both = bricks(r#"{"conditions":["Hand traps>=1","Bricks>=1"],"goal":2,"trials":0}"#);
    assert_eq!(both, bricks(r#"{"conditions":["Bricks>=1"],"trials":0}"#));
    // One of the six starters, and four of the 28 cards that are none of the three.
    assert_eq!(said(of(&both[0], "hand")), "0 Bricks, 1 Starters, 0 Hand traps");
    close(num(of(&both[0], "p")), 6.0 * choose(28, 4) / choose(40, 5), 1e-12);
}

fn table_host(live: Option<Source>) -> Desk {
    let cards = (1..=12)
        .map(|n| Card {
            atk: Some(1000 + n * 100),
            def: Some(1000),
            level: Some(4),
            ..card(n, &format!("Card {n}"), "Normal Monster", "normal", "")
        })
        .collect();
    let b: Vec<(i32, usize)> = (1..=6).map(|n| (n, 5)).chain([(7, 10)]).collect();
    let s: Vec<(i32, usize)> = (8..=12).map(|n| (n, 8)).collect();
    let decks = vec![entry("b", "Fen", copies(&b), Vec::new()), entry("s", "Ember", copies(&s), Vec::new())];
    Desk { cards, decks, groups: Vec::new(), games: Vec::new(), live }
}

fn api(host: &Desk) -> WorldApi<'_> {
    let mut next = 40;
    // The app's own chance picks the seed of a table that names none; a new one each time is what matters here.
    let fresh = move || {
        next += 1;
        next
    };
    WorldApi::new(host, Limits::default(), |_| (), fresh)
}

fn call(api: &mut WorldApi, name: &str, text: &str) -> Element {
    api.call(name, &args(text)).expect("an answer")
}

fn text(e: &Element) -> String {
    json::to_text(e)
}

#[test]
fn a_table_takes_a_seed_and_who_goes_first_and_is_never_seed_one_by_default() {
    let host = table_host(None);
    let mut api = api(&host);
    let a = call(&mut api, "duelNew", r#"{"a":"b","b":"s"}"#);
    let b = call(&mut api, "duelNew", r#"{"a":"b","b":"s"}"#);
    // Each is fresh, and says which.
    assert_ne!(of(&a, "seed"), of(&b, "seed"));
    let state = |api: &mut WorldApi, h: i32| call(api, "duelState", &format!(r#"{{"h":{h}}}"#));
    assert_ne!(state(&mut api, 0), state(&mut api, 1), "two fresh seeds, two deals");
    // The same seed deals the same hands; who goes first is the script's.
    let c = call(&mut api, "duelNew", r#"{"a":"b","b":"s","seed":7,"first":1}"#);
    let d = call(&mut api, "duelNew", r#"{"a":"b","b":"s","seed":7}"#);
    assert_eq!(said(of(&c, "seed")), "7");
    assert_eq!(said(of(&c, "first")), "1");
    assert_eq!(said(of(&c, "active")), "1");
    assert_eq!(said(of(&d, "active")), "0");
    let hands = |api: &mut WorldApi, h: i32| text(of(&state(api, h), "seats"));
    assert_eq!(hands(&mut api, 2), hands(&mut api, 3));
}

#[test]
fn the_script_moves_both_seats_and_a_table_that_ends_is_no_record() {
    let host = table_host(None);
    let mut api = api(&host);
    call(&mut api, "duelNew", r#"{"a":"b","b":"s","seed":11}"#);
    let line = |api: &mut WorldApi, h: i32, line: &str, seat: i32| {
        call(api, "duelDo", &format!(r#"{{"h":{h},"line":"{line}","seat":{seat}}}"#))
    };
    // Each seat moved by the script, through the line Ai plays with; the menu's lines are what `do` takes.
    let menu = call(&mut api, "duelMoves", r#"{"h":0,"seat":0}"#);
    let mut lines = list(&menu).iter().map(|m| said(of(m, "line")));
    let summon = lines.find(|l| l.starts_with("s h")).expect("a summon").to_string();
    for (move_, seat) in [("m1", 0), (summon.as_str(), 0), ("end", 0), ("draw", 1)] {
        let done = text(&line(&mut api, 0, move_, seat));
        assert!(done.contains("\"ok\":true"), "{move_}: {done}");
    }
    assert_eq!(call(&mut api, "duelResult", r#"{"h":0}"#), Element::Null, "no ending while it goes on");
    let end = line(&mut api, 0, "concede", 1);
    let ended = of(&end, "ended");
    assert_eq!(said(of(ended, "winner")), "0");
    // A sandbox: its ending is the script's to read, kind "scripted", never a record.
    assert_eq!(said(of(ended, "kind")), SCRIPTED);
    assert_eq!(said(of(ended, "seed")), "11");
    assert_eq!(said(of(&call(&mut api, "duelResult", r#"{"h":0}"#), "winner")), "0");
    // A finished table takes no more moves.
    assert!(text(&line(&mut api, 0, "draw", 0)).contains("the duel is over"));
    // A question is still no move.
    call(&mut api, "duelNew", r#"{"a":"b","b":"s","seed":12}"#);
    assert!(text(&line(&mut api, 1, "?hand", 0)).contains("asks the table something"));
}

fn setup(name: &str, deck: &DeckEntry) -> SeatSetup {
    SeatSetup {
        name: name.to_string(),
        main: deck.deck.main.iter().map(|c| c.0).collect(),
        extra: Vec::new(),
        deck_id: Some(deck.id.clone()),
        deck_name: deck.name.clone(),
    }
}

/// A live duel: the person (seat 0) and Ai (seat 1) dealt five each; the person summons a card, sets one and sends one to
/// the GY; Ai sets a card.
fn live() -> DuelGame {
    let decks = table_host(None).decks;
    let header = DuelHeader {
        id: "live-1".to_string(),
        seed: 99,
        seats: vec![setup("You", &decks[0]), setup("Ai", &decks[1])],
        ..DuelHeader::default()
    };
    let mut g = DuelGame::start(&header, 0).expect("a duel");
    let hands: Vec<Vec<i32>> = g.state.seats.iter().map(|s| s.hand.to_vec()).collect();
    let to = |uid: i32, to: Place, pos: Option<CardPosition>, how: &str| {
        DuelAction::Move(Move { uid, to, pos, how: Some(how.into()), over: false })
    };
    let zone = |seat, kind, index| Place::Zone(Zone { seat, kind, index });
    let gy = Place::Pile(Pile { seat: 0, kind: PileKind::Gy, at: None });
    let (up, down) = (Some(CardPosition::FaceUpAtk), Some(CardPosition::FaceDownAtk));
    let played = [
        (0, to(hands[0][0], zone(0, ZoneKind::Monster, 2), up, "normal")),
        (0, to(hands[0][1], zone(0, ZoneKind::Spell, 1), down, "set")),
        (0, to(hands[0][2], gy, None, "send")),
        (0, DuelAction::EndTurn),
        (1, to(hands[1][0], zone(1, ZoneKind::Spell, 0), down, "set")),
    ];
    for (seat, action) in played {
        g = g.act(&[action], Some(seat), 0, false, None, &[]).expect("a move").game;
    }
    g
}

/// A table as its file writes it.
fn table_text(g: &DuelGame) -> String {
    neue_core::kotlinx::encode(&*g.state, &DuelCodec::JSON).expect("writes")
}

fn codes(s: &DuelState, uids: &[i32]) -> Vec<i32> {
    uids.iter().map(|u| s.cards.get(*u).expect("a card").code).collect()
}

#[test]
fn a_fork_holds_what_ais_seat_sees_and_nothing_else() {
    let g = live();
    let before = table_text(&g);
    let src = DuelFork::source(&g, 1, brief::SELF).expect("a source");
    assert!(src.header.seats[0].main.is_empty(), "the other seat's decklist is not Ai's to know");
    let fork = DuelFork::table(&src, 5, "f1");
    let (s, live) = (&fork.state, &g.state);
    // The person's hand, Deck and set card: unknown cards, by count and place, never a passcode.
    let unknown = |uids: &[i32]| codes(s, uids).iter().all(|c| *c == DuelFork::UNKNOWN);
    assert_eq!(s.seats[0].hand.len(), live.seats[0].hand.len());
    assert!(unknown(&s.seats[0].hand));
    assert_eq!(s.seats[0].deck.len(), live.seats[0].deck.len());
    assert!(unknown(&s.seats[0].deck));
    assert!(unknown(&[s.seats[0].spells[1].expect("a set card")]));
    // What Ai's seat sees, as it is: the face-up monster and the GY, its own hand and its set card.
    let monster = |t: &DuelState| codes(t, &[t.seats[0].monsters[2].expect("a monster")]);
    assert_eq!(monster(live), monster(s));
    assert_eq!(codes(live, &live.seats[0].gy), codes(s, &s.seats[0].gy));
    assert_eq!(codes(live, &live.seats[1].hand), codes(s, &s.seats[1].hand));
    let set = |t: &DuelState| codes(t, &[t.seats[1].spells[0].expect("a set card")]);
    assert_eq!(set(live), set(s));
    // Its own Deck: its list less what it sees, the same cards in an order of the fork's own.
    let mine = |t: &DuelState| {
        let mut all = codes(t, &t.seats[1].deck);
        all.sort_unstable();
        all
    };
    assert_eq!(mine(live), mine(s));
    // No passcode of the person's hidden cards anywhere in the fork that Ai's seat could not see.
    let seen: Vec<i32> =
        live.cards.values().filter(|c| DuelSight::sees(live, c.uid, Some(1))).map(|c| c.code).collect();
    let theirs = s.cards.values().filter(|c| c.owner == 0);
    assert!(theirs.map(|c| c.code).all(|c| c == DuelFork::UNKNOWN || seen.contains(&c)));
    assert_eq!((live.turn, live.active), (s.turn, s.active));
    let lp = |t: &DuelState| t.seats.iter().map(|x| x.lp).collect::<Vec<_>>();
    assert_eq!(lp(live), lp(s));
    // The live duel is read, never changed.
    assert_eq!(before, table_text(&g));
    // With full knowledge the fork is the table, its Decks shuffled.
    let full = DuelFork::table(&DuelFork::source(&g, 1, brief::FULL).expect("a source"), 5, "f2").state;
    assert_eq!(codes(live, &live.seats[0].hand), codes(&full, &full.seats[0].hand));
}

#[test]
fn a_fork_is_a_table_of_its_own_and_says_where_it_came_from() {
    let host = table_host(Some(DuelFork::source(&live(), 1, brief::SELF).expect("a source")));
    let mut forked = api(&host);
    let t = call(&mut forked, "duelNew", r#"{"fork":true,"seed":3}"#);
    assert_eq!(said(of(&t, "forkOf")), "live-1");
    assert_eq!(said(of(&t, "active")), "1", "the turn as it stands");
    let end = call(&mut forked, "duelDo", r#"{"h":0,"line":"concede","seat":0}"#);
    assert_eq!(said(of(of(&end, "ended"), "kind")), SCRIPTED);
    // No duel in play: a fork is refused in words.
    let none = table_host(None);
    let e = api(&none).call("duelNew", &args(r#"{"fork":true}"#));
    assert!(matches!(&e, Err(Unanswered::Said(why)) if why.contains("no duel in play")), "{e:?}");
}

// ---- Names that hold commas (`docs/improve/names-with-commas.md`), which Kotlin's instruments read only in quotes. ----

fn with_commas() -> Desk {
    let monster = |n, name| card(n, name, "Effect Monster", "effect", "");
    Desk {
        cards: vec![
            monster(1, "Lamp, Keeper of Tin"),
            monster(2, "Kettle"),
            monster(3, "Fern"),
            monster(4, "Moss"),
            monster(5, "Fern, Moss"),
            monster(6, "Filler"),
        ],
        decks: vec![entry("d1", "Commas", copies(&[(1, 2), (2, 3), (3, 1), (4, 1), (5, 3), (6, 30)]), Vec::new())],
        groups: groups(&[("Bricks, mostly", &[2])]),
        games: Vec::new(),
        live: None,
    }
}

fn one_condition(condition: &str) -> String {
    format!(r#"{{"conditions":["{}"],"trials":0}}"#, condition.replace('"', "\\\""))
}

#[test]
fn the_instruments_read_a_name_with_a_comma_in_a_list() {
    let asked = |condition: &str| exact_first(&run("openings", &one_condition(condition), &with_commas()), 0);
    close(asked("any(Lamp, Keeper of Tin, Kettle)>=1"), at_least_one(40, 5), 1e-12);
    close(asked("any(\"Lamp, Keeper of Tin\", Kettle)>=1"), at_least_one(40, 5), 1e-12);
    close(asked("any(Bricks, mostly, Lamp, Keeper of Tin)>=1"), at_least_one(40, 5), 1e-12);
    close(asked("any(\"Fern\", \"Moss\")>=1"), at_least_one(40, 2), 1e-12);
    close(asked("any(\"Fern, Moss\")>=1"), at_least_one(40, 3), 1e-12);
    let why = |condition: &str| refused("openings", &one_condition(condition), &with_commas());
    assert_eq!(why("any(Fern, Moss)>=1"), "\u{201c}Fern, Moss\u{201d} can be read two ways. Put each name in quotes.");
    let lost = why("any(Lamp, Keeper of Tin, Zebra)>=1");
    assert!(lost.starts_with("\u{201c}Zebra\u{201d} is neither"), "{lost}");
    let ending = " Quote a name that holds a comparison sign; any(a, b)>=1 is one of several. Put a name that holds a comma in quotes.";
    assert!(lost.ends_with(ending), "{lost}");
}

#[test]
fn a_role_with_a_comma_is_one_role() {
    let ask = |goal: &str| {
        let goal = goal.replace('"', "\\\"");
        let ask = format!(r#"{{"roles":{{"Lamps, lit":[3,6],"Bells":[3,6]}},"size":40,"goal":"{goal}"}}"#);
        run("optimize", &ask, &with_commas()).lines
    };
    assert_eq!(ask("any(Lamps, lit, Bells)>=1")[1..], ask("any(\"Lamps, lit\", Bells)>=1")[1..]);
}
