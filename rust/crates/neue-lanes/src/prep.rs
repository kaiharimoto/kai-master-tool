//! Prep's lanes (R7.4a), in the shape `ParityPrep.kt` wrote Kotlin's answers: `prep-day` and `prep-odds`.
//!
//! A double held exactly is answered as its bits; one that passed through `exp`, `ln` or `cos` within [`NEAR`], and
//! whatever is decided from it exactly.

use neue_core::ai::meta::field_builder;
use neue_core::deck::deck_validator::{DeckIssue, DeckValidation, IssueSeverity};
use neue_core::kotlin::java_hash_map::JavaHashMap;
use neue_core::kotlinx::{self, Config, Typed};
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::prep::backtest::{self, Call, Score};
use neue_core::prep::decklist_sheet::{self, Content, Line};
use neue_core::prep::event_odds;
use neue_core::prep::ledger_record::{Record, RecordSeat};
use neue_core::prep::matchup_ledger::{self, Difference};
use neue_core::prep::opponent_match::{self, Opponent};
use neue_core::prep::policy::{self, Swiss};
use neue_core::prep::practice_plan::{self, Kind, Step};
use neue_core::prep::test_stats::{self, Other, Prior, Rate, Rates, Row, TurnCall};
use neue_core::prep::{drill, prep_model, prep_plan};
use neue_core::siding::deck_siding::{self, DeckSiding, SidePlan};
use neue_core::siding::side_coverage;
use neue_core::stored::generated::{DrillStat, PrepDoc, PrepEvent, PrepProfile, TestGame, WebEntry};
use neue_core::world::match_math::{self, FieldDraws, Interval};
use neue_parity::{Within, double_bits, from_hex};
use serde_json::{Value, json};

/// The tolerance of every field written `near`: R4's (relative 1e-9, absolute 1e-12), set before the lane first ran.
const NEAR: Within = Within { relative: 1e-9, absolute: 1e-12 };

/// The passcodes' base: `ParityPrep.BASE`.
const BASE: i32 = 900_000_000;

/// `ParityPrep.json`: defaults left out.
const PLAIN: Config = Config::DEFAULT;

// ---- reading the input, shared with Shootout's lanes ----------------------------------------------------------------

pub(crate) fn field<'a>(input: &'a Value, key: &str) -> &'a Value {
    input.get(key).unwrap_or_else(|| panic!("the input has no {key:?}: {input}"))
}

pub(crate) fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    field(input, key).as_str().unwrap_or_else(|| panic!("{key:?} is not text: {input}"))
}

pub(crate) fn text_of(v: &Value) -> String {
    v.as_str().unwrap_or_else(|| panic!("not text: {v}")).to_string()
}

pub(crate) fn text_or_none<'a>(input: &'a Value, key: &str) -> Option<&'a str> {
    input.get(key).and_then(Value::as_str)
}

pub(crate) fn long_of(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("not a whole number: {v}"))
}

pub(crate) fn long(input: &Value, key: &str) -> i64 {
    long_of(field(input, key))
}

pub(crate) fn int_of(v: &Value) -> i32 {
    i32::try_from(long_of(v)).unwrap_or_else(|_| panic!("not an Int: {v}"))
}

pub(crate) fn int(input: &Value, key: &str) -> i32 {
    int_of(field(input, key))
}

pub(crate) fn flag(input: &Value, key: &str) -> bool {
    field(input, key).as_bool().unwrap_or_else(|| panic!("{key:?} is not true or false: {input}"))
}

pub(crate) fn list<'a>(input: &'a Value, key: &str) -> &'a [Value] {
    field(input, key).as_array().unwrap_or_else(|| panic!("{key:?} is not a list: {input}"))
}

pub(crate) fn ints(input: &Value, key: &str) -> Vec<i32> {
    list(input, key).iter().map(int_of).collect()
}

pub(crate) fn texts(input: &Value, key: &str) -> Vec<String> {
    list(input, key).iter().map(text_of).collect()
}

pub(crate) fn cards(input: &Value, key: &str) -> Vec<CardId> {
    ints(input, key).into_iter().map(CardId).collect()
}

/// A double the fixtures hold as its bits.
pub(crate) fn dbl_of(v: &Value) -> f64 {
    let bytes: [u8; 8] = from_hex(text(v, "bits")).and_then(|b| b.try_into().ok()).expect("16 hex digits");
    f64::from_bits(u64::from_be_bytes(bytes))
}

pub(crate) fn dbl(input: &Value, key: &str) -> f64 {
    dbl_of(field(input, key))
}

pub(crate) fn deck(v: &Value) -> Deck {
    Deck { main: cards(v, "main"), extra: cards(v, "extra"), side: cards(v, "side") }
}

/// A document written by Kotlin's serializer inside the input, read by the port's.
pub(crate) fn typed<T: Typed>(v: &Value, config: &Config) -> T {
    kotlinx::decode(&v.to_string(), config).unwrap_or_else(|e| panic!("{e}: {v}"))
}

/// The port's own writing of a document, as a value.
pub(crate) fn written<T: Typed>(value: &T, config: &Config) -> Value {
    let text = kotlinx::encode(value, config).unwrap_or_else(|e| panic!("{e}"));
    serde_json::from_str(&text).expect("the port writes JSON")
}

pub(crate) fn bits(x: f64) -> Value {
    double_bits(x)
}

pub(crate) fn near(x: f64) -> Value {
    neue_parity::near(x, NEAR)
}

fn games(input: &Value) -> Vec<TestGame> {
    list(input, "games").iter().map(|g| typed(g, &PLAIN)).collect()
}

fn games_json(games: &[TestGame]) -> Value {
    Value::Array(games.iter().map(|g| written(g, &PLAIN)).collect())
}

fn entries(input: &Value) -> Vec<WebEntry> {
    list(input, "entries").iter().map(|e| typed(e, &PLAIN)).collect()
}

fn event(input: &Value) -> Option<PrepEvent> {
    Some(field(input, "event")).filter(|e| !e.is_null()).map(|e| typed(e, &PLAIN))
}

fn shares_of(v: &Value) -> Vec<(String, i32)> {
    v.as_array().expect("shares").iter().map(|s| (text_of(&s[0]), int_of(&s[1]))).collect()
}

fn shares_json(shares: &[(String, i32)]) -> Value {
    json!(shares)
}

fn name(card: CardId) -> String {
    format!("Made-up {}", card.0 - BASE)
}

/// `ParityPrep.isExtra`.
fn is_extra(card: CardId) -> Option<bool> {
    match card.0 - BASE {
        11..=19 => Some(true),
        30 => None,
        _ => Some(false),
    }
}

fn siding(v: &Value) -> DeckSiding {
    let mut root = neue_core::json::Object::default();
    root.put(deck_siding::KEY, neue_core::json::parse(&v.to_string()).expect("a siding"));
    deck_siding::read(Some(&root))
}

// ---- prep-day -------------------------------------------------------------------------------------------------------

/// `prep-day`.
pub fn prep_day(input: &Value) -> Value {
    match text(input, "op") {
        "policy" => json!({
            "round": policy::ROUND_MINUTES, "siding": policy::SIDING_MINUTES, "report": policy::REPORT_MINUTES,
            "rules": policy::RULES,
        }),
        "swiss" => swiss(input),
        "cut" => {
            let (rounds, players) = (int(input, "rounds"), int(input, "players"));
            let s = Swiss { rounds, day1: rounds, day2: 0, top_cut: int(input, "cut") };
            json!({ "record": policy::cut_record(s, players), "chance": policy::cut_chance(0.6, s, players).map(bits) })
        }
        "byes" => {
            let byes: Vec<(i32, i32)> = list(input, "byes").iter().map(|b| (int_of(&b[0]), int_of(&b[1]))).collect();
            json!({ "players": policy::players_for_rounds(int(input, "one"), &byes) })
        }
        "date" => {
            let t = text_or_none(input, "text");
            let day = Some("2026-12-22");
            json!({
                "day": prep_plan::epoch_day(t),
                "between": prep_plan::days_between(day, t),
                "back": prep_plan::days_between(t, day),
            })
        }
        "day" => {
            json!({ "date": prep_plan::iso_of(long(input, "day")), "words": prep_plan::days_words(long(input, "day")) })
        }
        "days-words" => json!({ "words": prep_plan::days_words(long(input, "days")) }),
        "milestones" => prep_plan::milestones(&event(input).expect("an event"), text(input, "today"))
            .into_iter()
            .map(|m| json!({ "id": m.id, "label": m.label, "date": m.date, "days": m.days }))
            .collect(),
        "checklist" => json!(prep_plan::checklist(&event(input).expect("an event"))),
        "score" | "due" | "due-none" | "next" | "kind" | "keys" => drills(input),
        "doc-put" | "doc-remove" | "doc-record" | "post-side" | "most-games" => documents(input),
        "check" => check(input),
        "legal" => {
            let plan = SidePlan { out: cards(input, "out"), into: cards(input, "into"), ..SidePlan::default() };
            json!({ "problem": deck_siding::legal_after(&deck(field(input, "deck")), &plan, is_extra) })
        }
        "kept" => {
            let (kept, proposed) = (deck(field(input, "deck")), deck(field(input, "proposed")));
            json!({ "problem": deck_siding::check(&kept, &proposed, is_extra) })
        }
        "coverage" => coverage(input),
        "split-name" => {
            let (first, last) = decklist_sheet::split_name(text(input, "name"));
            json!([first, last])
        }
        "content" => content(input),
        "layout" => layout(),
        "constants" => constants(),
        "pages" => {
            let lines = |n: i32| -> Vec<Line> { (0..n).map(|i| Line { count: 1, name: format!("{i}") }).collect() };
            let [monsters, spells, traps, side, extra] = ints(input, "lines")[..] else { panic!("five columns") };
            let sheet = Content {
                monsters: lines(monsters),
                spells: lines(spells),
                traps: lines(traps),
                side: lines(side),
                extra: lines(extra),
                ..Content::default()
            };
            json!({ "pages": sheet.pages() })
        }
        other => panic!("no op {other:?}"),
    }
}

fn swiss(input: &Value) -> Value {
    let (tier, players) = (int(input, "tier"), int(input, "players"));
    let s = policy::swiss(tier, players);
    let chance = [-0.5, 0.0, 0.31, 0.5, 0.625, 0.7, 0.9, 1.0, 1.5].map(|p| policy::cut_chance(p, s, players).map(bits));
    json!({
        "rounds": s.rounds, "day1": s.day1, "day2": s.day2, "cut": s.top_cut, "twoDays": s.two_days(),
        "record": policy::cut_record(s, players),
        "decklist": policy::decklist_required(tier), "sleeves": policy::sleeves_required(tier),
        "chance": chance,
    })
}

fn stat(v: &Value) -> DrillStat {
    typed(v, &PLAIN)
}

fn drills(input: &Value) -> Value {
    let stat_json = |s: &DrillStat| written(s, &PLAIN);
    match text(input, "op") {
        "score" => {
            let of = |key: &str| ints(input, key);
            let s = drill::score(&of("planOut"), &of("planIn"), &of("out"), &of("into"));
            json!({
                "score": [s.out_right, s.out_wrong, s.out_missed, s.in_right, s.in_wrong, s.in_missed],
                "perfect": s.perfect(),
                "fraction": bits(s.fraction()),
                "after": list(input, "stats")
                    .iter()
                    .map(|v| stat_json(&drill::update(&stat(v), s, 9000)))
                    .collect::<Vec<_>>(),
            })
        }
        "due" => {
            let s = stat(field(input, "stat"));
            let words: Vec<String> =
                list(input, "times").iter().map(|t| drill::due_words(Some(&s), long_of(t))).collect();
            json!({
                "at": drill::due_at(Some(&s)), "words": words,
                "right": stat_json(&drill::answered(&s, true, 77)), "wrong": stat_json(&drill::answered(&s, false, 78)),
            })
        }
        "due-none" => {
            let words = [0, 5, -86_400_000].map(|now| drill::due_words(None, now));
            json!({ "at": drill::due_at(None), "words": words })
        }
        "next" => {
            let keys = texts(input, "keys");
            let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
            let stats: Vec<(String, DrillStat)> =
                list(input, "stats").iter().map(|s| (text_of(&s[0]), stat(&s[1]))).collect();
            json!({ "next": drill::next(&keys, &stats, long(input, "now")) })
        }
        "kind" => json!({ "misplay": drill::is_misplay(text(input, "key")) }),
        "keys" => json!([drill::key("m-1", prep_model::FIRST), drill::misplay_key("r-9", 14)]),
        other => panic!("no op {other:?}"),
    }
}

fn documents(input: &Value) -> Value {
    let doc = || typed::<PrepDoc>(field(input, "doc"), &PLAIN);
    let doc_json = |d: &PrepDoc| written(d, &PLAIN);
    match text(input, "op") {
        "doc-put" => doc_json(&doc().put(event(input).expect("an event"))),
        "doc-record" => doc_json(&doc().record(typed(field(input, "game"), &PLAIN))),
        // After each of them in turn, against the first's opponent.
        "most-games" => {
            let all = games(input);
            let most = |n: usize| {
                let d = PrepDoc { games: all[..n].to_vec(), ..neue_core::kotlinx::constant("{}") };
                d.most_games(Some("d1"), "o1")
            };
            (0..=all.len()).map(most).collect::<Vec<_>>().into()
        }
        "doc-remove" => {
            let (d, id) = (doc(), text(input, "id"));
            json!({
                "event": doc_json(&d.remove_event(id)),
                "game": doc_json(&d.remove_game(if id == "a" { "g2" } else { id })),
                "found": d.event(Some(id)).map(|e| &e.name),
                "active": d.active_event().map(|e| &e.name),
            })
        }
        "post-side" => {
            let game = |n: i32| -> TestGame {
                typed(
                    &json!({ "id": "g", "at": 1, "deckId": null, "opponent": "o", "opponentName": "", "turn": "FIRST",
                             "game": n, "result": "W" }),
                    &PLAIN,
                )
            };
            json!([-1, 0, 1, 2, 3].map(|n| game(n).post_side()))
        }
        other => panic!("no op {other:?}"),
    }
}

fn check(input: &Value) -> Value {
    let issues = list(input, "issues")
        .iter()
        .map(|i| DeckIssue {
            severity: if i[0] == "ERROR" { IssueSeverity::Error } else { IssueSeverity::Warning },
            message: text_of(&i[1]),
            section: None,
            card: None,
        })
        .collect();
    let extra: Option<&dyn Fn(CardId) -> Option<bool>> = if flag(input, "extra") { Some(&is_extra) } else { None };
    prep_plan::check(
        &deck(field(input, "deck")),
        &DeckValidation { issues },
        &siding(field(input, "siding")),
        int(input, "tier"),
        extra,
    )
    .into_iter()
    .map(|i| json!({ "ok": i.ok, "title": i.title, "detail": i.detail, "warning": i.warning }))
    .collect()
}

fn coverage(input: &Value) -> Value {
    let opponents: Vec<side_coverage::Opponent> = list(input, "opponents")
        .iter()
        .map(|o| side_coverage::Opponent {
            name: text(o, "name").to_string(),
            share: int(o, "share"),
            matchup: Some(field(o, "siding"))
                .filter(|s| !s.is_null())
                .and_then(|s| siding(s).matchups.into_iter().next()),
        })
        .collect();
    let c = side_coverage::of(&deck(field(input, "deck")), &opponents, is_extra);
    let one_order = |m: &[side_coverage::Moved]| m.windows(2).all(|w| w[0].share.to_bits() != w[1].share.to_bits());
    let ordered = one_order(&c.out_against_most) && one_order(&c.in_against_most);
    let moved = |m: &[side_coverage::Moved]| -> Value {
        let mut m = m.to_vec();
        // Kotlin's order of two at one share is no order of its own: the exporter writes them by turn and card.
        m.sort_by(|a, b| {
            b.share.total_cmp(&a.share).then(a.turn.title().cmp(b.turn.title())).then(a.card.0.cmp(&b.card.0))
        });
        m.iter().map(|m| json!({ "card": m.card.0, "turn": m.turn.title(), "share": bits(m.share) })).collect()
    };
    let mut out = json!({
        "cards": c.cards.iter().map(|s| json!({
            "card": s.card.0, "held": s.held, "needed": s.needed, "first": bits(s.first), "second": bits(s.second),
            "against": s.against, "dead": s.dead(), "short": s.short(),
        })).collect::<Vec<_>>(),
        "dead": c.dead_copies,
        "out": moved(&c.out_against_most),
        "into": moved(&c.in_against_most),
        "unplannedFirst": bits(c.unplanned_first),
        "unplannedSecond": bits(c.unplanned_second),
        "unplanned": c.unplanned,
        "illegal": c.illegal.iter().map(|p| json!([p.opponent, p.turn.title(), p.words])).collect::<Vec<_>>(),
        "equal": c.equal_weights,
        "size": c.side_size,
        "deadWords": c.dead_words(),
        "ordered": ordered,
        "item": prep_plan::coverage(&c, name).map(|i| json!([i.title, i.detail, format!("{} {}", i.ok, i.warning)])),
    });
    if ordered {
        out["guide"] = json!(c.guide_lines(name));
        out["words"] = json!(c.words(name));
    }
    out
}

fn content(input: &Value) -> Value {
    let pool: Vec<Card> = list(input, "cards")
        .iter()
        .map(|c| Card {
            id: CardId(int(c, "id")),
            name: text(c, "name").to_string(),
            type_name: text(c, "type").to_string(),
            frame_type: text(c, "frame").to_string(),
            ..Card::default()
        })
        .collect();
    let profile: PrepProfile =
        typed(&json!({ "name": "Madeup Player", "cardGameId": "0000000000", "country": "Nowhere" }), &PLAIN);
    let event = event(input);
    let find = |id: CardId| pool.iter().find(|c| c.id == id);
    let c = prep_plan::content(&deck(field(input, "deck")), "Made-up Deck", find, &profile, event.as_ref());
    let lines = |l: &[Line]| -> Vec<String> { l.iter().map(|l| format!("{} {}", l.count, l.name)).collect() };
    json!({
        "fields": [c.player_name, c.card_game_id, c.country, c.event_name, c.event_date, c.deck_name],
        "monsters": lines(&c.monsters), "spells": lines(&c.spells), "traps": lines(&c.traps),
        "side": lines(&c.side), "extra": lines(&c.extra),
        "total": c.main_total(), "text": decklist_sheet::plain_text(&c),
    })
}

fn layout() -> Value {
    let numbers = [
        decklist_sheet::WIDTH,
        decklist_sheet::HEIGHT,
        decklist_sheet::MARGIN_LEFT,
        decklist_sheet::MARGIN_TOP,
        decklist_sheet::CONTENT_WIDTH,
        decklist_sheet::GUTTER,
        decklist_sheet::ROW,
        decklist_sheet::NAME_SIZE,
        decklist_sheet::NAME_MIN,
    ];
    let height = |rows: usize| bits(f64::from(decklist_sheet::column_height(u16::try_from(rows).expect("a few rows"))));
    json!({
        "numbers": numbers.map(|n| bits(f64::from(n))),
        "rows": [decklist_sheet::MAIN_ROWS, decklist_sheet::SIDE_ROWS],
        "height": [height(decklist_sheet::MAIN_ROWS), height(decklist_sheet::SIDE_ROWS)],
    })
}

// ---- prep-odds ------------------------------------------------------------------------------------------------------

fn rate_of(v: &Value) -> Rate {
    Rate::new(int_of(&v[0]), int_of(&v[1]))
}

fn rate_json(r: Rate) -> Value {
    json!([r.wins, r.games])
}

fn row_json(r: &Row) -> Value {
    let rates =
        [r.first, r.second, r.pre_side, r.post_side, r.all, r.pre_first, r.pre_second, r.post_first, r.post_second];
    json!({ "opponent": r.opponent, "name": r.name, "rates": rates.map(rate_json), "minutes": r.avg_minutes.map(bits) })
}

fn interval_json(i: Interval) -> Value {
    json!({ "point": bits(i.point), "low": near(i.low), "high": near(i.high) })
}

fn step_json(s: &Step) -> Value {
    json!({
        "opponent": s.opponent, "name": s.name, "kind": s.kind.name(), "games": s.games,
        "before": bits(s.before), "after": bits(s.after),
    })
}

fn bits_all(xs: &[f64]) -> Value {
    xs.iter().map(|x| bits(*x)).collect()
}

/// `prep-odds`.
pub fn prep_odds(input: &Value) -> Value {
    match text(input, "op") {
        "rate" | "difference" | "difference-words" | "best-of-three" | "binomial" | "match" | "fits" | "call"
        | "step" | "odds-words" => one_number(input),
        "log" => log(input),
        "by-card" => test_stats::by_card(&games(input))
            .into_iter()
            .map(|c| json!([c.card, rate_json(c.opened), rate_json(c.decided), c.games()]))
            .collect(),
        "matrix" => test_stats::matrix(&games(input), None).iter().map(row_json).collect(),
        "bricks" => {
            test_stats::bricks(&games(input), dbl(input, "first"), dbl(input, "second")).map_or(Value::Null, |b| {
                json!({
                    "bricked": b.bricked, "games": b.games, "expected": bits(b.expected), "p": near(b.p_at_least),
                    "tooMany": b.too_many(), "words": test_stats::brick_words(b),
                })
            })
        }
        "mirrored" => {
            let names = texts(input, "names");
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            test_stats::mirrored(&games(input), text_or_none(input, "mine"), &names)
                .into_iter()
                .map(|g| g.opponent)
                .collect()
        }
        "field" => shares_json(&test_stats::field(&entries(input))),
        "event" | "event-defaults" => event_reading(input),
        "rounds" => score_json(&backtest::score_games(&games(input), text_or_none(input, "deck"))),
        "scored" => {
            let calls = list(input, "calls")
                .iter()
                .map(|c| Call {
                    event: "e".to_string(),
                    round: 1,
                    opponent: text_of(&c[0]),
                    name: text_of(&c[1]),
                    at: 5,
                    said: dbl_of(&c[2]),
                    won: c[3].as_bool().expect("won or lost"),
                    before: 0,
                })
                .collect();
            score_json(&backtest::score(calls, usize::try_from(int(input, "undecided")).expect("a count")))
        }
        "records" | "gather" | "every" | "select" | "source" => ledger(input),
        "fold" | "earlier" | "alike" => opponents(input),
        other => panic!("no op {other:?}"),
    }
}

/// A rate, a match, a call or a step on its own.
fn one_number(input: &Value) -> Value {
    match text(input, "op") {
        "rate" => {
            let r = rate_of(field(input, "rate"));
            let wilson: Vec<Value> = [1.96, 1.0, 1.281_551_565_544_600_4]
                .iter()
                .flat_map(|z| {
                    let (low, high) = r.wilson(*z);
                    [bits(low), bits(high)]
                })
                .collect();
            let smooth = [(0.5, 4), (0.3, 0), (0.75, 10), (0.4, -3)]
                .map(|(rate, weight)| bits(test_stats::smooth(Some(r), Prior { rate, weight })));
            json!({
                "pct": bits(r.pct()), "wilson": wilson, "plus": rate_json(r.plus(Rate::new(2, 5))),
                "words": matchup_ledger::rate_words(r), "shrunk": bits(match_math::shrunk(r)), "smooth": smooth,
            })
        }
        "difference" => matchup_ledger::difference(rate_of(field(input, "a")), rate_of(field(input, "b"))).map_or(
            Value::Null,
            |d| {
                json!({
                    "points": bits(d.points), "low": bits(d.low), "high": bits(d.high), "clear": d.clear(),
                    "words": matchup_ledger::difference_words(d),
                })
            },
        ),
        "difference-words" => {
            let d = Difference { points: dbl(input, "points"), low: dbl(input, "low"), high: dbl(input, "high") };
            json!({ "words": matchup_ledger::difference_words(d), "clear": d.clear() })
        }
        "best-of-three" => {
            let (a, b) = (rate_of(field(input, "a")), rate_of(field(input, "b")));
            let i = match_math::best_of_three(a, b, dbl(input, "level"), int(input, "grid"));
            json!({ "point": bits(i.point), "low": bits(i.low), "high": bits(i.high) })
        }
        "binomial" => near(test_stats::binomial_at_least(int(input, "k"), int(input, "n"), dbl(input, "p"))),
        "match" => {
            let r: Vec<f64> = list(input, "rates").iter().map(dbl_of).collect();
            let all = Rates::from_array(r.try_into().expect("four rates"));
            let two = Rates::alike(all.g1_first, all.g1_second);
            let win: Vec<Value> = [true, false]
                .iter()
                .flat_map(|f| [bits(test_stats::match_win(all, *f)), bits(test_stats::match_win(two, *f))])
                .collect();
            let timed: Vec<Value> = [-1, 0, 1, 2, 3, 4]
                .iter()
                .flat_map(|fits| [true, false].map(|f| bits(test_stats::match_win_timed(all, *fits, f))))
                .collect();
            json!({ "win": win, "timed": timed })
        }
        "fits" => list(input, "minutes")
            .iter()
            .map(|m| {
                let avg = (!m.is_null()).then(|| dbl_of(m));
                let fit = [policy::ROUND_MINUTES, 40, 0].map(|round| test_stats::games_that_fit(avg, round));
                json!(fit)
            })
            .collect(),
        "call" => {
            let c = TurnCall { second_better: dbl(input, "better"), games: int(input, "games") };
            json!({
                "choice": c.choice(test_stats::SURE), "sure": c.choice(0.95), "words": event_odds::call_words(c),
            })
        }
        "step" => {
            let step = Step {
                opponent: "k".to_string(),
                name: "Made-up One".to_string(),
                kind: Kind::ENTRIES[usize::try_from(int(input, "kind")).expect("a kind")],
                games: int(input, "games"),
                before: dbl(input, "before"),
                after: dbl(input, "after"),
            };
            json!({ "words": practice_plan::words(&step), "gain": bits(step.gain()) })
        }
        "odds-words" => {
            let i = Interval { point: dbl(input, "point"), low: dbl(input, "low"), high: dbl(input, "high") };
            json!({ "words": event_odds::words(i, int(input, "games")) })
        }
        op => panic!("prep-odds does not know {op:?}"),
    }
}

fn log(input: &Value) -> Value {
    let games = games(input);
    let rows = test_stats::matrix(&games, text_or_none(input, "deck"));
    let each: Vec<Option<&Row>> = rows.iter().map(Some).chain([None]).collect();
    let sets: Vec<Vec<(String, i32)>> = list(input, "shares").iter().map(shares_of).collect();
    let prior = |rate: f64, weight: i32| Prior { rate, weight };
    let rest = Some(Other { share: 25, match_win: 0.42 });
    let half = Prior::default();
    let calls: Vec<Value> = each
        .iter()
        .map(|r| {
            let c = test_stats::turn_call(*r, 200);
            json!({ "better": near(c.second_better), "games": c.games, "words": event_odds::call_words(c) })
        })
        .collect();
    let expected: Vec<Value> = sets
        .iter()
        .flat_map(|s| {
            [
                bits(test_stats::expected(&rows, s, half, None, false)),
                bits(test_stats::expected(&rows, s, prior(0.45, 6), rest, true)),
                bits(test_stats::expected(&rows, s, half, Some(Other { share: 0, match_win: 0.9 }), false)),
            ]
        })
        .collect();
    let steps: Vec<Value> = sets
        .iter()
        .flat_map(|s| {
            let all = practice_plan::steps(&rows, s, 5, None);
            let few = practice_plan::steps(&rows, s, 12, Some(Other { share: 40, match_win: 0.5 }));
            [all.iter().map(step_json).collect::<Value>(), few.iter().take(3).map(step_json).collect()]
        })
        .collect();
    let field: Vec<Value> = sets
        .iter()
        .flat_map(|s| {
            let timed = FieldDraws { draws: 120, seed: 9, level: 0.8, other: rest, timed: true };
            [FieldDraws { draws: 300, ..FieldDraws::default() }, timed]
                .map(|how| interval_json(match_math::field(&rows, s, how)))
        })
        .collect();
    json!({
        "rows": rows.iter().map(row_json).collect::<Vec<_>>(),
        "against": each.iter().flat_map(|r| [
            bits(test_stats::match_against(*r, half, false)),
            bits(test_stats::match_against(*r, prior(0.4, 7), true)),
        ]).collect::<Vec<_>>(),
        "smoothed": each.iter().flat_map(|r| [
            bits_all(&test_stats::smoothed(*r, half).array()),
            bits_all(&test_stats::smoothed(*r, prior(0.35, 2)).array()),
            bits_all(&test_stats::rates(*r, |r| r.map_or(0.25, Rate::pct)).array()),
        ]).collect::<Vec<_>>(),
        "calls": calls,
        "risk": test_stats::time_risk(&rows, policy::ROUND_MINUTES),
        "risk60": test_stats::time_risk(&rows, 60),
        "expected": expected,
        "steps": steps,
        "field": field,
    })
}

fn event_reading(input: &Value) -> Value {
    let (games, entries) = (games(input), entries(input));
    let event = event(input).expect("an event");
    if text(input, "op") == "event-defaults" {
        let r = event_odds::read(&games, &entries, &event, Some("d1"), Some("Made-up Mine"), 4000);
        return interval_json(r.interval.expect("a field"));
    }
    let r = event_odds::read(&games, &entries, &event, text_or_none(input, "mine"), text_or_none(input, "name"), 200);
    json!({
        "rows": r.rows.iter().map(row_json).collect::<Vec<_>>(),
        "shares": shares_json(&r.shares),
        "interval": r.interval.map(interval_json),
        "games": r.games,
        "other": r.other.map(|o| json!([o.share, bits(o.match_win)])),
        "rounds": r.swiss.map(|s| s.rounds),
        "cut": r.cut.map(bits),
        "record": r.cut_record,
        "next": r.next.as_ref().map(step_json),
        "calls": r.calls.iter()
            .map(|(k, c)| json!({ "opponent": k, "better": near(c.second_better), "games": c.games }))
            .collect::<Vec<_>>(),
        "nextWords": r.next.as_ref().map(practice_plan::words),
    })
}

fn score_json(s: &Score) -> Value {
    json!({
        "calls": s.calls.iter().map(|c| json!({
            "event": c.event, "round": c.round, "opponent": c.opponent, "name": c.name, "at": c.at, "said": bits(c.said),
            "won": c.won, "before": c.before, "error": bits(c.error()),
        })).collect::<Vec<_>>(),
        "numbers": bits_all(&[s.brier, s.skill, s.ece]),
        "bins": s.bins.iter()
            .map(|b| json!([b.n, bits(b.from), bits(b.to), bits(b.said), bits(b.won)]))
            .collect::<Vec<_>>(),
        "matchups": s.matchups.iter()
            .map(|m| json!([m.opponent, m.name, m.calls, bits(m.brier), bits(m.said), bits(m.won)]))
            .collect::<Vec<_>>(),
        "undecided": s.undecided,
        "words": backtest::words(s),
    })
}

fn records(input: &Value) -> Vec<Record> {
    let some = |v: &Value, key: &str| text_or_none(v, key).map(ToString::to_string);
    list(input, "records")
        .iter()
        .map(|r| Record {
            id: text(r, "id").to_string(),
            ended: long(r, "ended"),
            seats: list(r, "seats")
                .iter()
                .map(|s| RecordSeat {
                    name: text(s, "name").to_string(),
                    deck_id: some(s, "deck"),
                    deck_name: text(s, "deckName").to_string(),
                    player: text(s, "player").to_string(),
                    connection: some(s, "connection"),
                    model: some(s, "model"),
                    deck_print: some(s, "print"),
                    brought: some(s, "brought"),
                })
                .collect(),
            first: int(r, "first"),
            winner: Some(field(r, "winner")).filter(|w| !w.is_null()).map(int_of),
            what_if: flag(r, "whatIf"),
            kind: some(r, "kind"),
            created: r["created"].as_i64().unwrap_or(0),
            rolled: r["rolled"].as_bool().unwrap_or(false),
            game: r["game"].as_i64().map_or(0, |n| i32::try_from(n).expect("a game")),
        })
        .collect()
}

fn ledger(input: &Value) -> Value {
    match text(input, "op") {
        "records" => games_json(&matchup_ledger::from_records(&records(input), text(input, "deck"))),
        "gather" => {
            let prep: Vec<TestGame> = list(input, "prep").iter().map(|g| typed(g, &PLAIN)).collect();
            let lineage: Vec<(&str, &str)> = list(input, "lineage")
                .iter()
                .map(|l| (l[0].as_str().expect("a deck"), l[1].as_str().expect("a print")))
                .collect();
            games_json(&matchup_ledger::gather(&prep, &records(input), "d1", &lineage))
        }
        "every" => {
            let prep: Vec<TestGame> = list(input, "prep").iter().map(|g| typed(g, &PLAIN)).collect();
            games_json(&matchup_ledger::every(&prep, &records(input)))
        }
        "select" => {
            let extra = texts(input, "extra");
            let extra: Vec<&str> = extra.iter().map(String::as_str).collect();
            let kept = matchup_ledger::select(&games(input), &extra);
            json!({
                "ids": kept.iter().map(|g| &g.id).collect::<Vec<_>>(),
                "sources": matchup_ledger::by_source(&kept).into_iter().map(|(s, r)| {
                    json!([s, rate_json(r), s == matchup_ledger::PEOPLE, matchup_ledger::source_name(s)])
                }).collect::<Vec<_>>(),
                "versions": matchup_ledger::by_version(&kept).into_iter().map(|v| {
                    json!([v.print, rate_json(v.all), rate_json(v.first), rate_json(v.second), v.last])
                }).collect::<Vec<_>>(),
            })
        }
        "source" => json!({ "name": matchup_ledger::source_name(text(input, "source")) }),
        other => panic!("no op {other:?}"),
    }
}

fn opponents(input: &Value) -> Value {
    match text(input, "op") {
        "earlier" => {
            let n = int(input, "n");
            json!({ "in": opponent_match::words(n, true), "out": opponent_match::words(n, false) })
        }
        "alike" => {
            let mut weights = JavaHashMap::new();
            for (c, w) in [(1, 0.1), (2, 0.7), (3, 0.05)] {
                weights.put(BASE + c, w);
            }
            let of = |key: &str| -> Vec<CardId> { ints(input, key).iter().map(|c| CardId(BASE + c)).collect() };
            bits(field_builder::similarity(&of("a"), &of("b"), &weights))
        }
        "fold" => {
            let today: Vec<Opponent> = list(input, "opponents")
                .iter()
                .map(|o| Opponent {
                    id: text(o, "id").to_string(),
                    name: text(o, "name").to_string(),
                    cards: cards(o, "cards"),
                    covers: cards(o, "covers"),
                })
                .collect();
            let known = |id: &str| list(input, "known").iter().find(|k| text(k, "id") == id).map(|k| cards(k, "cards"));
            let mut f = opponent_match::fold(&games(input), &today, known, flag(input, "include"));
            f.earlier.sort();
            let weights = opponent_match::weights(&today);
            let mut weights: Vec<&(i32, f64)> = weights.iter().collect();
            weights.sort_by_key(|(c, _)| *c);
            json!({
                "games": games_json(&f.games), "earlier": f.earlier, "total": f.earlier_total(), "included": f.included,
                "weights": weights.iter().map(|(c, w)| json!([c, near(*w)])).collect::<Vec<_>>(),
            })
        }
        other => panic!("no op {other:?}"),
    }
}

/// The constants themselves, some of which only a screen reads.
fn constants() -> Value {
    use neue_core::prep::ledger_record;

    let mut out = json!({});
    out["prep_model.DECKLIST_NEURON"] = json!(prep_model::DECKLIST_NEURON);
    out["prep_model.DECKLIST_ONLINE"] = json!(prep_model::DECKLIST_ONLINE);
    out["prep_model.DECKLIST_PAPER"] = json!(prep_model::DECKLIST_PAPER);
    out["prep_model.FIRST"] = json!(prep_model::FIRST);
    out["prep_model.SECOND"] = json!(prep_model::SECOND);
    out["prep_model.WIN"] = json!(prep_model::WIN);
    out["prep_model.LOSS"] = json!(prep_model::LOSS);
    out["prep_model.DRAW"] = json!(prep_model::DRAW);
    out["prep_model.REASON_BRICK"] = json!(prep_model::REASON_BRICK);
    out["prep_model.REASON_INTERRUPTED"] = json!(prep_model::REASON_INTERRUPTED);
    out["prep_model.REASON_OUTPLAYED"] = json!(prep_model::REASON_OUTPLAYED);
    out["prep_model.REASON_TIME"] = json!(prep_model::REASON_TIME);
    out["prep_model.REASON_OTHER"] = json!(prep_model::REASON_OTHER);
    out["prep_model.SOURCE_PERSON"] = json!(prep_model::SOURCE_PERSON);
    out["prep_model.SOURCE_AI"] = json!(prep_model::SOURCE_AI);
    out["prep_model.SOURCE_SELF"] = json!(prep_model::SOURCE_SELF);
    out["prep_model.SOURCE_LOUNGE"] = json!(prep_model::SOURCE_LOUNGE);
    out["prep_model.SOURCE_AI_VS_AI"] = json!(prep_model::SOURCE_AI_VS_AI);
    out["prep_model.BY_AI"] = json!(prep_model::BY_AI);
    out["drill.MISPLAY"] = json!(drill::MISPLAY);
    out["drill.TOP_BOX"] = json!(drill::TOP_BOX);
    out["prep_plan.SWAPS"] = json!(prep_plan::SWAPS);
    out["backtest.COIN"] = json!(bits(backtest::COIN));
    out["backtest.ENOUGH"] = json!(backtest::ENOUGH);
    out["backtest.EDGES"] = json!(backtest::EDGES.map(bits));
    out["opponent_match.SAME"] = json!(bits(opponent_match::SAME));
    out["side_coverage.MOST"] = json!(bits(side_coverage::MOST));
    out["match_math.PRIOR_GAMES"] = json!(match_math::PRIOR_GAMES);
    out["ledger_record.LOUNGE"] = json!(ledger_record::LOUNGE);
    out["ledger_record.AI_VS_AI"] = json!(ledger_record::AI_VS_AI);
    out["matchup_ledger.OTHERS"] = json!(matchup_ledger::OTHERS);
    out
}
