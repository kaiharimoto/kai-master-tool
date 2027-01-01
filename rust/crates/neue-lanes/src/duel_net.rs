//! A duel's replays and two players over a network (R7.3b): a record stepped, cut and written in, a move put into the past,
//! the messages between two apps, and what the host makes of a guest's. The shapes are `ParityDuelNet.kt`'s.

use std::fmt::Debug;

use crate::sums::hex_text;
use neue_core::board::board_card::DuelPhase;
use neue_core::duel::Thrown;
use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::log::{DuelCodec, DuelGame, DuelHeader, DuelRecord};
use neue_core::duel::net::asked::Asked;
use neue_core::duel::net::duel_wire::{self, Hello, Intent, Refused, Update, Wire};
use neue_core::duel::net::hello_gate::{self, HelloGate};
use neue_core::duel::net::pair_code::{self, Table};
use neue_core::duel::net::{duel_host, duel_mirror, net_replay};
use neue_core::duel::opening::Opening;
use neue_core::duel::provenance::Provenance;
use neue_core::duel::replay::past;
use neue_core::duel::replay::replays::{self, ReplayUnit};
use neue_core::duel::state::DuelState;
use neue_core::duel::text::command;
use neue_core::duel::view::DuelView;
use neue_core::kotlin;
use serde_json::{Value, json};

use crate::duel::{field, int, record_text, text, text_of};
use crate::duel_match::game;
use crate::duel_tables::{Cards, actions_in, or, packed, screaming, words};

/// `ParityDuelNet.held`: a long text by its hash and its length.
pub(crate) fn held(t: &str) -> String {
    let long = kotlin::length(t);
    if long <= 600 { t.to_string() } else { format!("{} {long}", hex_text(t)) }
}

/// The first of a text's hash.
pub(crate) fn short(t: &str) -> String {
    hex_text(t)[..16].to_string()
}

pub(crate) fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    field(v, key).as_array().unwrap_or_else(|| panic!("{key:?} is no list"))
}

pub(crate) fn whole(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("no number: {v}"))
}

pub(crate) fn small(v: &Value) -> i32 {
    i32::try_from(whole(v)).expect("an Int")
}

/// A number or none, from what may be null.
pub(crate) fn seat_of(v: &Value) -> Option<i32> {
    v.as_i64().map(|n| i32::try_from(n).expect("an Int"))
}

/// As Kotlin says what may be null.
pub(crate) fn said<T: ToString>(v: Option<T>) -> String {
    v.map_or_else(|| "null".to_string(), |v| v.to_string())
}

/// `ParityDuelAi.ai(seat)`.
pub(crate) fn ai(seat: Option<i32>) -> Provenance {
    Provenance {
        by: Provenance::AI.to_string(),
        ai_seat: seat,
        ai_knows: Some("self".to_string()),
        ..Provenance::default()
    }
}

/// What a case's packed list held before it was packed.
fn unpacked(v: &Value) -> Vec<Value> {
    let of = list(v, "of");
    let Some(is) = v.get("is").and_then(Value::as_array) else { return of.to_vec() };
    is.iter().map(|i| of[usize::try_from(whole(i)).expect("a place")].clone()).collect()
}

/// A list a case may hold as its own text.
fn plain(v: &Value) -> Value {
    v.as_str().map_or_else(|| v.clone(), |t| serde_json::from_str(t).expect("a list"))
}

// ---- duel-replays ---------------------------------------------------------------------------------------------------

/// `duel-replays`.
pub fn duel_replays(input: &Value) -> Value {
    match text(input, "op") {
        "parse" => past::parse(text(input, "text"))
            .map_or(Value::Null, |(turn, phase)| json!(format!("{turn} {}", screaming(&phase)))),
        "replay" => or(replay(input)),
        op => panic!("no such question: {op}"),
    }
}

fn kept(r: &DuelRecord) -> String {
    short(&DuelCodec::encode(r).expect("writes"))
}

fn replay(input: &Value) -> Result<Value, Thrown> {
    let r = DuelCodec::decode(text(input, "record")).expect("a record");
    let n = r.entries.len();
    let at: Vec<i32> = list(input, "at").iter().map(small).collect();
    let over = |ask: &dyn Fn(i32) -> Result<Value, Thrown>| -> Value { at.iter().map(|k| or(ask(*k))).collect() };
    let place = |k: i32| usize::try_from(k).unwrap_or(usize::MAX);
    let kept = |r: Result<DuelRecord, Thrown>| r.map(|r| json!(kept(&r)));
    let added: Vec<(Option<i32>, Vec<DuelAction>)> =
        list(input, "added").iter().map(|a| (seat_of(field(a, "seat")), actions_in(field(a, "do")))).collect();
    let each = |ask: &dyn Fn(usize, i32) -> Result<Value, Thrown>| -> Value {
        (0..added.len()).map(|i| over(&|k| ask(i, k))).collect()
    };
    let units = [ReplayUnit::Group, ReplayUnit::Phase, ReplayUnit::Turn];
    let e = &r.entries;
    let mut gone = Vec::new();
    for turn in 0..=int(input, "turns") {
        for phase in DuelPhase::ENTRIES {
            gone.push(json!(past::index_in(&r.header, e, turn, *phase)?));
        }
    }
    let stamped = |i: usize, k: i32| {
        let made = past::stamp(&r.header, e, k, &added[i].1);
        Ok(json!(short(&made.iter().map(text_of).collect::<Vec<_>>().join("\n"))))
    };
    let branch = |k: i32| {
        let g = replays::branch(&r, k)?;
        Ok(json!(format!("{} {} {} {}", g.cursor, g.floor, short(&record_text(&g)), short(&text_of(&*g.state)))))
    };
    let lp = DuelAction::Lp(action::Lp { seat: 1, delta: 0, set: Some(5) });
    let marks = replays::marks(e);
    Ok(json!({
        "next": units.map(|u| (0..=n + 1).map(|k| replays::next(e, k, u)).collect::<Vec<_>>()),
        "previous": units.map(|u| (0..=n).map(|k| replays::previous(e, k, u)).collect::<Vec<_>>()),
        "marks": marks.iter().map(|m| format!("{} {} {}", m.at, m.kind, m.text)).collect::<Vec<_>>(),
        "refused": replays::refused(&r)?,
        "table": hex_text(&text_of(&*replays::timeline(&r).at(i32::try_from(n).expect("a log"))?.0)),
        "deleted": over(&|k| kept(replays::delete(&r, place(k)))),
        "cut": over(&|k| kept(replays::delete_group(&r, place(k)))),
        "inserted": each(&|i, k| {
            let (seat, a) = &added[i];
            let by = (i % 2 == 0).then(|| ai(*seat));
            kept(replays::insert(&r, k, a, *seat, 90 + i64::try_from(i).expect("small"), by.as_ref()))
        }),
        "altered": over(&|k| kept(replays::alter(&r, place(k), &lp))),
        "noted": over(&|k| kept(replays::annotate(&r, k, "what if", (k % 2 == 0).then_some(0)))),
        "branched": over(&branch),
        "past": packed(gone),
        "stamped": each(&stamped),
        "dealt": each(&|i, k| Ok(json!(past::redeals(&r.header, e, k, &added[i].1, added[i].0)?))),
    }))
}

// ---- duel-wire ------------------------------------------------------------------------------------------------------

/// A message read and written back, and whether what was written reads as the same.
pub(crate) fn message<T: Debug>(
    text: &str,
    decode: &dyn Fn(&str) -> Option<T>,
    encode: &dyn Fn(&T) -> Option<String>,
) -> (Value, bool) {
    let Some(w) = decode(text) else { return (Value::Null, false) };
    let Some(again) = encode(&w) else { return (json!("throws"), false) };
    let same = decode(&again).is_some_and(|x| format!("{x:?}") == format!("{w:?}"));
    (json!(held(&again)), same)
}

fn hello() -> Hello {
    let one = kinds(r#"{"t":"hello","name":"South","main":[900000303],"deckName":"Made-up"}"#);
    let Wire::Hello(hello) = one else { panic!("no hello") };
    hello
}

fn kinds(text: &str) -> Wire {
    duel_wire::decode(text).expect("a message")
}

/// `PairCode.Table`, as Kotlin says one.
fn paired(t: Option<Table>) -> String {
    said(t.map(|t| format!("Table(host={}, port={}, secret={})", t.host, t.port, t.secret)))
}

/// `duel-wire`.
pub fn duel_wire(input: &Value) -> Value {
    match text(input, "op") {
        "message" => {
            // An intent is made again as a guest's page makes one.
            let encode = |w: &Wire| match w {
                Wire::Intent(i) => {
                    let mut made = Intent::new(i.seq, i.actions(), i.force);
                    (made.seen, made.deck) = (i.seen, i.deck.clone());
                    duel_wire::encode(&Wire::Intent(made)).ok()
                }
                other => duel_wire::encode(other).ok(),
            };
            let (again, same) = message(text(input, "text"), &duel_wire::decode, &encode);
            json!({ "again": again, "same": same })
        }
        "numbers" => {
            let mut out = vec![
                duel_wire::PROTO.to_string(),
                hello_gate::FREE.to_string(),
                hello_gate::FIRST_WAIT_MS.to_string(),
                net_replay::REFUSED.to_string(),
                duel_host::LOOKS.to_string(),
            ];
            out.extend(duel_wire::ALL.map(str::to_string));
            json!(out)
        }
        "gate" => {
            let mut gate = HelloGate::default();
            let tried = |t: &Value| {
                let t: Vec<i64> = t.as_array().expect("a try").iter().map(whole).collect();
                let small = |n: i64| i32::try_from(n).expect("an Int");
                let one = Hello { proto: small(t[0]), secret: small(t[1]), ..hello() };
                json!(gate.judge(&one, 7, &format!("192.0.2.{}", t[2]), t[3]))
            };
            packed(list(input, "tries").iter().map(tried).collect())
        }
        "kept" => {
            let g = game(field(input, "game"));
            let mut another = g.header.clone();
            another.id = "another".to_string();
            let asked = |net: bool| {
                [
                    net_replay::keep_refusal(net, Some(&g.state)),
                    net_replay::keep_refusal(net, None),
                    net_replay::review_refusal(net, Some(&g), &g.header),
                    net_replay::review_refusal(net, Some(&g), &another),
                    net_replay::review_refusal(net, None, &g.header),
                ]
                .map(|why| (why == Some(net_replay::REFUSED)).to_string())
            };
            json!([asked(true), asked(false)].concat())
        }
        "networked" => {
            let read = |r: &Value| {
                let record = DuelCodec::decode(r.as_str().expect("a record")).expect("a record");
                let g = DuelGame::of(&record).expect("a game");
                let [all, none] = [0, g.cursor].map(|from| net_replay::keeps_left(&g, from));
                format!("{} {all} {none}", net_replay::networked(&g))
            };
            let mut out: Vec<String> = list(input, "records").iter().map(read).collect();
            out.extend([net_replay::LEFT.to_string(), net_replay::id(1_790_000_000_000)]);
            json!(out)
        }
        "paired" => {
            let one = |t: &Value| {
                let at = |i: usize| t[i].as_str().expect("a word").to_string();
                let number = |i: usize| at(i).parse().expect("an Int");
                let code = pair_code::encode(&Table { host: at(0), port: number(1), secret: number(2) });
                said(code.map(|c| {
                    let (read, qr) = (paired(pair_code::decode(&c)), pair_code::qr(&c));
                    format!("{c} {read} {} {qr}", paired(pair_code::from_qr(&qr)))
                }))
            };
            json!(list(input, "tables").iter().map(one).collect::<Vec<_>>())
        }
        "typed" => {
            let one = |c: &String| format!("{} {}", paired(pair_code::decode(c)), paired(pair_code::from_qr(c)));
            json!(words(input, "codes").iter().map(one).collect::<Vec<_>>())
        }
        op => panic!("no such question: {op}"),
    }
}

// ---- duel-host ------------------------------------------------------------------------------------------------------

/// What is told of a Deck laid open, and the table drawn with it.
fn opened(input: &Value) -> Result<Value, Thrown> {
    let g = game(field(input, "game"));
    let cards = Cards::of(input);
    let header = DuelHeader { id: "remote".into(), ..DuelHeader::default() };
    let [mut rolls, mut ended] = [(*g.state).clone(), (*g.state).clone()];
    (rolls.opening, ended.conceded) = (Some(Opening::default()), Some(1));
    let mut out = Vec::new();
    for seat in 0..2 {
        let view = DuelView::of(&g.state, Some(seat), g.header.seed)?;
        let told = duel_host::deck(&g.state, seat, &cards);
        out.extend([&*g.state, &rolls, &ended].map(|s| json!(duel_host::deck(s, seat, &cards))));
        for deck in [&told[..], told.get(1..).unwrap_or_default(), &[]] {
            let drawn = duel_mirror::opened(&view, &header, Some(deck))?;
            out.push(json!(hex_text(&text_of(&*drawn.state))));
        }
        for deck in [Some(&told[..]), None] {
            let drawn = duel_mirror::opened(&view, &header, deck)?;
            let mut asks = Vec::new();
            for line in words(input, "lines") {
                let read = command::parse(&line, &drawn.state, seat, &cards, 0, false)?;
                asks.push(duel_mirror::asks_of_deck(&read, seat).to_string());
            }
            out.push(json!(asks));
        }
    }
    Ok(json!(out))
}

/// What the seat was told is in its Deck, where the case says.
fn told(input: &Value) -> Option<Vec<i32>> {
    input.get("deck").map(|_| list(input, "deck").iter().map(small).collect())
}

/// `duel-host`.
pub fn duel_host(input: &Value) -> Value {
    match text(input, "op") {
        "resolve" => {
            let g = game(field(input, "game"));
            let secret = whole(field(input, "secret"));
            let one = |ask: &Value| match duel_host::resolve(
                &g.state,
                int(input, "seat"),
                secret,
                &actions_in(&plain(ask)),
                told(input).as_deref(),
            ) {
                Ok(made) => json!(held(&made.iter().map(text_of).collect::<Vec<_>>().join("\n"))),
                Err(why) => json!({ "no": why }),
            };
            packed(unpacked(field(input, "asks")).iter().map(one).collect())
        }
        "late" => or(late(input)),
        "settle" => settled(input),
        "asked" => asked(input),
        "update" => or(updates(input)),
        "opened" => or(opened(input)),
        "refs" => {
            let places: Vec<i32> = list(input, "places").iter().map(small).collect();
            let made: Vec<i32> =
                (0..3).flat_map(|s| places.iter().map(move |i| duel_mirror::deck_ref(s, *i))).collect();
            let read = |r: &Value| said(duel_mirror::deck_of(small(r)).map(|(seat, i)| format!("({seat}, {i})")));
            json!({ "made": made, "read": list(input, "refs").iter().map(read).collect::<Vec<_>>() })
        }
        "sizes" => list(input, "sizes")
            .iter()
            .map(|s| {
                let at = |i: usize| usize::try_from(whole(&s[i])).expect("a size");
                json!([duel_host::too_large(at(0), at(1), at(2)), duel_host::too_large(at(0), at(1), 0)])
            })
            .collect(),
        "clip" => {
            let one = |t: &String| [1, 2, 3, 4, 500, duel_host::MAX_TEXT].map(|n| duel_host::clip(t, n));
            json!(words(input, "texts").iter().flat_map(one).collect::<Vec<_>>())
        }
        "hellos" => list(input, "hellos")
            .iter()
            .map(|h| {
                let Wire::Hello(h) = kinds(h.as_str().expect("a message")) else { panic!("no hello") };
                json!([held(&text_of(&duel_host::guest_seat(&h))), duel_host::knows(&h, 4660)])
            })
            .collect(),
        op => panic!("no such question: {op}"),
    }
}

fn late(input: &Value) -> Result<Value, Thrown> {
    let (g, seat) = (game(field(input, "game")), int(input, "seat"));
    let mut out = Vec::new();
    for ask in unpacked(field(input, "asks")) {
        let moves = actions_in(&plain(&ask));
        for seen in list(input, "seen") {
            out.push(duel_host::late(&g, seat, &moves, seat_of(seen))?);
        }
    }
    Ok(json!(out))
}

fn settled(input: &Value) -> Value {
    let (g, seat, cards) = (game(field(input, "game")), int(input, "seat"), Cards::of(input));
    let one = |ask: &Value| {
        let made = duel_host::settle(&g.state, seat, actions_in(&plain(ask)), &cards);
        or(made.map(|made| json!(made.iter().map(text_of).collect::<Vec<_>>().join("\n"))))
    };
    packed(unpacked(field(input, "asks")).iter().map(one).collect())
}

fn asked(input: &Value) -> Value {
    let moves: Vec<Vec<DuelAction>> =
        unpacked(field(input, "moves")).iter().map(|ask| actions_in(&plain(ask))).collect();
    let mut a = Asked::default();
    let mut said = |step: &String| {
        let p: Vec<&str> = step.split(' ').collect();
        let number = |i: usize| p.get(i).map(|n| n.parse::<i32>().expect("a number"));
        match p[0] {
            "ask" => {
                let at = usize::try_from(number(1).expect("which")).expect("a place");
                let intent = a.intent(&moves[at], p.len() > 2, None);
                return intent.map(|w| duel_wire::encode(&Wire::Intent(w)).expect("writes"));
            }
            "update" => {
                let view = DuelView::of(&DuelState::default(), None, 0).expect("a view");
                let cursor = number(1).expect("where");
                a.hears(&Wire::Update(Update {
                    cursor,
                    view,
                    lines: Vec::new(),
                    waiting_for: None,
                    take_back_from: None,
                    heard: number(2),
                    unmade: p.get(3).map(ToString::to_string),
                    deck: None,
                    score: None,
                    game: None,
                    taken: None,
                }));
            }
            "refused" => a.hears(&Wire::Refused(Refused { seq: number(1).expect("which"), reason: "No".into() })),
            "again" => a.again(),
            "back" => a.back(),
            "lost" => return a.lost(),
            "waiting" => return Some(a.waiting().to_string()),
            "takesBack" => return Some(a.takes_back().to_string()),
            _ => a.hears(&Wire::Bye),
        }
        None
    };
    json!(words(input, "steps").iter().map(&mut said).collect::<Vec<_>>())
}

fn updates(input: &Value) -> Result<Value, Thrown> {
    let g = game(field(input, "game"));
    let cards = Cards::of(input);
    let secret = g.header.seed;
    let mut out = Vec::new();
    for seat in [0, 1] {
        for k in list(input, "from") {
            let from = usize::try_from(whole(k)).expect("a place");
            let asked = (from != 0).then_some(1 - seat);
            let u = duel_host::update(&g, Some(seat), from, secret, &cards, asked)?;
            out.push(json!(hex_text(&duel_wire::encode(&Wire::Update(u)).expect("writes"))));
        }
        for viewer in [Some(seat), None, Some(-1)] {
            let view = DuelView::of(&g.state, viewer, secret)?;
            let mut unnamed = view.clone();
            unnamed.seats.iter_mut().for_each(|s| s.name = " ".to_string());
            let mirror = duel_mirror::state(&unnamed, &["Someone".to_string()])?;
            let m: DuelGame = duel_mirror::game(&view, &g.header)?;
            let table = hex_text(&text_of(&*m.state));
            let same = text_of(&m.header) == text_of(&g.header);
            out.push(json!([
                hex_text(&text_of(&mirror)),
                format!("{table} {} {} {} {same}", m.cursor, m.floor, m.entries.len())
            ]));
        }
    }
    Ok(json!(out))
}
