//! The Lounge (R7.3b): what its rules let people change, the messages at its door, who may try a passcode, and a room's
//! table with the Ai that may sit at it and the one that is asked. The shapes are `ParityLounge.kt`'s.

use crate::sums::hex_text;
use neue_core::duel::Thrown;
use neue_core::duel::lounge::ai_spend::AiSpend;
use neue_core::duel::lounge::lounge_auth::{CAP, Lockouts, MAX_WAIT_MS};
use neue_core::duel::lounge::lounge_decks::{self, Kept};
use neue_core::duel::lounge::lounge_gate::{self, Ip, LoungeSessions, PasscodeGate};
use neue_core::duel::lounge::lounge_match::{self, MatchScore};
use neue_core::duel::lounge::lounge_probe::{self, Asked, Came};
use neue_core::duel::lounge::lounge_rules::{self, LoungeAsk, SeatAi, SetRoom};
use neue_core::duel::lounge::lounge_talk;
use neue_core::duel::lounge::lounge_wire::{self, TalkEntry};
use neue_core::duel::lounge::room_ai::{self, Cued, Does, Next, RoomAiMemo};
use neue_core::duel::lounge::room_table::{Made, PUBLIC, RoomTable, Viewer};
use neue_core::duel::lounge::rooms::{Lounge, Room};
use neue_core::duel::lounge::tunnel_token;
use neue_core::duel::matches::match_referee::MatchRules;
use neue_core::duel::net::duel_wire::{self, Wire};
use neue_core::duel::provenance::Provenance;
use neue_core::duel::search::seat_door::CueKind;
use neue_core::kotlinx::{self, Config};
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::update::release_track::DesktopOs;
use neue_parity::to_hex;
use serde_json::{Value, json};

use crate::duel::{field, int, read, record_text, text, text_of};
use crate::duel_match::{game, rules};
use crate::duel_net::{ai, held, list, message, said, seat_of, short, small, whole};
use crate::duel_tables::{Cards, or, packed, words};
use crate::swarm::{from_text, plain};

fn maybe(v: &Value) -> Option<String> {
    v.as_str().map(str::to_string)
}

fn size(v: &Value) -> usize {
    usize::try_from(whole(v)).expect("a size")
}

// ---- lounge-rules ---------------------------------------------------------------------------------------------------

fn score_of(v: &Value) -> Option<MatchScore> {
    v.as_str().map(from_text)
}

fn score(m: &MatchScore) -> Value {
    json!(plain(m))
}

fn ask_of(a: &Value) -> LoungeAsk {
    let w = |i: usize| maybe(&a[i]).unwrap_or_else(|| panic!("no word {i}: {a}"));
    let b = |i: usize| a[i].as_bool().expect("yes or no");
    match w(0).as_str() {
        "join" => LoungeAsk::Join { id: w(1), nick: w(2), host: b(3) },
        "drop" => LoungeAsk::Drop { id: w(1), now: whole(&a[2]) },
        "leave" => LoungeAsk::Leave { id: w(1) },
        "create" => LoungeAsk::Create { by: w(1), room_id: w(2), name: w(3) },
        "enter" => LoungeAsk::Enter { by: w(1), room: maybe(&a[2]) },
        "sit" => LoungeAsk::Sit { by: w(1), seat: small(&a[2]), now: whole(&a[3]), room: maybe(&a[4]) },
        "stand" => LoungeAsk::Stand { by: w(1) },
        "ready" => LoungeAsk::Ready { by: w(1), deck: w(2), deck_name: w(3) },
        "ask-swap" => LoungeAsk::AskSwap { by: w(1) },
        "answer-swap" => LoungeAsk::AnswerSwap { by: w(1), yes: b(2) },
        "seat-ai" => {
            LoungeAsk::SeatAi(SeatAi { by: w(1), seat: small(&a[2]), on: b(3), deck: maybe(&a[4]), deck_name: w(5) })
        }
        "set-room" => LoungeAsk::SetRoom(SetRoom {
            by: w(1),
            room: w(2),
            ai: a[3].as_bool(),
            public_only: a[4].as_bool(),
            best_of: seat_of(&a[5]),
            legal_only: a[6].as_bool(),
            ai_strength: maybe(&a[7]),
        }),
        "match" => LoungeAsk::Match { room: w(1), score: score_of(&a[2]) },
        "sided" => LoungeAsk::Sided { by: w(1), first: a[2].as_bool() },
        "ai-sided" => LoungeAsk::AiSided { room: w(1) },
        "close" => LoungeAsk::Close { by: w(1), room: w(2) },
        "kick" => LoungeAsk::Kick { by: w(1), who: w(2) },
        "playing" => LoungeAsk::Playing { room: w(1), on: b(2) },
        "tick" => LoungeAsk::Tick { now: whole(&a[1]) },
        other => panic!("no such ask: {other}"),
    }
}

fn asks(input: &Value) -> Value {
    let mut l: Lounge = from_text(text(input, "lounge"));
    let all = field(input, "whole").as_bool().expect("yes or no");
    let one = |a: &Value| {
        let answer = match lounge_rules::apply(&l, &ask_of(a)) {
            Err(why) => json!({ "no": why }),
            Ok(next) => {
                l = next;
                let t = plain(&l);
                json!(if all { t } else { short(&t) })
            }
        };
        let room = |r: &Room| {
            let open = said(r.open("m1"));
            format!("{}:{}:{}:{}:{}:{open}", r.id, r.can_start(), r.siding(), said(r.seated("m1")), r.barred("m1"))
        };
        let rooms: Vec<String> = l.rooms.iter().map(room).collect();
        let seat = |m: &str| said(l.seat_of(m).map(|(r, i)| format!("{}/{i}", r.id)));
        let seats = ["host", "m1", "m2", "m3"].map(seat);
        let nick = said(l.member("m2").map(|m| m.nick.clone()));
        let none = said(l.room(None).map(|r| r.id.clone()));
        let named = said(l.room(Some("r1")).map(|r| r.name.clone()));
        let leaving = said(l.room(Some("r1")).and_then(|r| r.leaving("m1")));
        let absent = said(l.room(Some("r1")).and_then(|r| r.absent("m1")).map(|(i, why)| format!("{i} {why}")));
        json!([answer, format!("{} {} {nick} {none} {named} {leaving} {absent}", rooms.join(" "), seats.join(" "))])
    };
    list(input, "asks").iter().map(one).collect()
}

const X: i32 = 900_000_000;

fn deck_of(v: &Value) -> Deck {
    let ids = |v: &Value| v.as_array().expect("cards").iter().map(|n| CardId(X + small(n))).collect();
    Deck { main: ids(&v[0]), extra: ids(&v[1]), side: ids(&v[2]) }
}

/// `lounge-rules`.
pub fn lounge_rules(input: &Value) -> Value {
    match text(input, "op") {
        "asks" => asks(input),
        "nicks" => json!(words(input, "texts").iter().map(|t| lounge_rules::nick(t)).collect::<Vec<_>>()),
        "scores" => {
            let named = [vec!["One".to_string(), "Two".to_string()], vec!["One".to_string()], Vec::new()];
            let one = |v: &Value| {
                let m = score_of(v).expect("a score");
                let (ready, first) = (lounge_match::ready(&m), lounge_match::first_next(&m));
                let after = [None, Some(0), Some(1), Some(2)]
                    .iter()
                    .flat_map(|w| [0, 1].map(|f| score(&lounge_match::after(&m, *w, f))))
                    .collect();
                let sided = (-1..=2)
                    .flat_map(|s| [None, Some(true), Some(false)].map(|f| score(&lounge_match::sided(&m, s, f))))
                    .collect();
                json!({
                    "is": format!("{} {} {} {ready} {first}", m.over(), said(m.winner()), m.game()),
                    "words": named.clone().map(|n| lounge_match::words(&m, &n)),
                    "after": packed(after),
                    "sided": packed(sided),
                })
            };
            list(input, "scores").iter().map(one).collect()
        }
        "starts" => list(input, "best")
            .iter()
            .map(small)
            .map(|n| json!([score(&lounge_match::start(n)), lounge_match::need(n)]))
            .collect(),
        "sidings" => {
            let extra = |id: CardId| match id.0 - X {
                101..=199 => Some(true),
                210..=999 => None,
                _ => Some(false),
            };
            let one = |p: &Value| json!(lounge_match::check(&deck_of(&p[0]), &deck_of(&p[1]), &extra));
            list(input, "pairs").iter().map(one).collect()
        }
        op => panic!("no such question: {op}"),
    }
}

// ---- lounge-wire ----------------------------------------------------------------------------------------------------

/// A made-up card, as many times as asked.
fn many(n: usize) -> String {
    format!("#main\n{}", "900000001\n".repeat(n))
}

/// `lounge-wire`.
pub fn lounge_wire(input: &Value) -> Value {
    match text(input, "op") {
        "message" => {
            let (again, same) = message(text(input, "text"), &lounge_wire::decode, &|w| lounge_wire::encode(w).ok());
            json!([again, same])
        }
        "longest" => {
            let say = text(input, "text");
            let padded = |more: usize| {
                let words = "x".repeat(lounge_wire::MAX_IN - say.len() + more);
                // Its one empty place, and no more: a text of many is padded to this length too, and not to this length at each.
                lounge_wire::decode(&say.replacen("\"\"", &format!("\"{words}\""), 1)).is_some().to_string()
            };
            json!([lounge_wire::MAX_IN.to_string(), lounge_wire::PROTO.to_string(), padded(0), padded(1)])
        }
        "deck" => {
            let source = text(input, "text");
            let Some(d) = lounge_decks::read(source) else { return Value::Null };
            let ids = |ids: &[CardId]| ids.iter().map(|c| c.0).collect::<Vec<_>>();
            let info = |issues: &[String]| plain(&lounge_decks::info("d1", "A deck", &d, issues));
            json!({
                "deck": [ids(&d.main), ids(&d.extra), ids(&d.side)],
                "large": lounge_decks::too_large(&d),
                "text": lounge_decks::text(source, &d).expect("writes"),
                "info": [info(&[]), info(&["too few".to_string()])],
            })
        }
        "long" => {
            let one = |n: &Value| {
                let d = lounge_decks::read(&many(size(n)));
                json!([d.as_ref().map(|d| d.main.len()), d.as_ref().and_then(lounge_decks::too_large)])
            };
            let mut out: Vec<Value> = list(input, "counts").iter().map(one).collect();
            out.extend([json!(lounge_decks::MAX_DECKS), json!(lounge_decks::MAX_TEXT)]);
            let exact = |more: usize| format!("900000001\n#{}", "x".repeat(lounge_decks::MAX_TEXT - 11 + more));
            out.extend([0, 1].map(|more| json!(lounge_decks::read(&exact(more)).is_some())));
            let side = |n: &Value| many(size(n)).replace("#main", "!side");
            let large = |n: &Value| lounge_decks::read(&side(n)).as_ref().and_then(lounge_decks::too_large);
            out.extend(list(input, "sides").iter().map(|n| json!(large(n))));
            json!(out)
        }
        "names" => json!(words(input, "texts").iter().map(|t| lounge_decks::name(t)).collect::<Vec<_>>()),
        "kept" => {
            const LATER: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };
            let one = |t: &String| json!(kotlinx::decode::<Kept>(t, &LATER).ok().map(|k| plain(&k)));
            words(input, "texts").iter().map(one).collect()
        }
        op => panic!("no such question: {op}"),
    }
}

// ---- lounge-gate ----------------------------------------------------------------------------------------------------

fn address(t: &str) -> Value {
    let one = |ip: Ip| {
        let hex = match ip {
            Ip::V4(b) => to_hex(&b),
            Ip::V6(b) => to_hex(&b),
        };
        format!("{hex} {} {} {}", ip.loopback(), ip.key(true), ip.key(false))
    };
    json!(lounge_gate::parse(t).map(one))
}

fn passcodes(input: &Value) -> Value {
    let mut gate = match list(input, "set") {
        [] => PasscodeGate::default(),
        [limit, window, more @ ..] => {
            let addresses = match more {
                [free, first, ..] => Lockouts::new(small(free), whole(first), MAX_WAIT_MS, CAP),
                _ => Lockouts::default(),
            };
            PasscodeGate::new(addresses, size(limit), whole(window))
        }
        [_] => panic!("half a set"),
    };
    let one = |t: &Value| {
        let (who, now) = (t[0].as_str().expect("an address"), whole(&t[1]));
        let waits = format!("{} {}", gate.wait_ms(who, now), gate.everyone_wait_ms(now));
        if t[2] == json!(true) {
            gate.passed(who);
        } else {
            gate.failed(who, now);
        }
        format!("{waits} {} {} {}", gate.wait_ms(who, now), gate.everyone_wait_ms(now), gate.addresses_kept())
    };
    let mut out: Vec<String> = list(input, "tries").iter().map(one).collect();
    out.extend([lounge_gate::FAILURES.to_string(), lounge_gate::WINDOW_MS.to_string()]);
    json!(out)
}

fn sessions(input: &Value) -> Value {
    let mut kept = LoungeSessions::new(3, 100);
    let one = |s: &Value| {
        let (what, at) = (s[0].as_str().expect("a step"), whole(&s[1]));
        let mut said = String::new();
        match what.split_at(1) {
            ("+", hash) => kept.add(hash, at),
            ("?", hash) => said = kept.has(hash, at).to_string(),
            _ => kept.clear(),
        }
        format!("{said} {}", kept.size())
    };
    let mut out: Vec<String> = list(input, "steps").iter().map(one).collect();
    out.extend([lounge_gate::MAX_SESSIONS.to_string(), lounge_gate::MAX_AGE_MS.to_string()]);
    json!(out)
}

/// `lounge-gate`.
pub fn lounge_gate(input: &Value) -> Value {
    match text(input, "op") {
        "addresses" => words(input, "texts").iter().map(|t| address(t)).collect(),
        "counted" => {
            assert_eq!(lounge_gate::HEADER, text(input, "header"));
            let forwarded = words(input, "forwarded");
            let one = |s: &String| {
                let mut of: Vec<Value> = forwarded.iter().map(|f| json!(lounge_gate::counted_as(s, Some(f)))).collect();
                of.push(json!(lounge_gate::counted_as(s, None)));
                packed(of)
            };
            words(input, "sockets").iter().map(one).collect()
        }
        "passcodes" => passcodes(input),
        "sessions" => sessions(input),
        "urls" => {
            let mut out: Vec<Value> = words(input, "texts").iter().map(|t| json!(lounge_probe::url(t, "n1"))).collect();
            out.push(json!(lounge_probe::PATH));
            json!(out)
        }
        "answers" => json!(words(input, "texts").iter().map(|t| lounge_probe::answer(t, t)).collect::<Vec<_>>()),
        "probes" => {
            let doors: Vec<Option<String>> = list(input, "doors").iter().map(maybe).collect();
            let mut out = Vec::new();
            for c in list(input, "came") {
                let came = Came { status: seat_of(&c[0]), body: c[1].as_str(), error: c[2].as_str() };
                for (door, nonce) in doors.iter().flat_map(|d| ["n1", "null"].map(|n| (d, n))) {
                    let asked = Asked { nonce, door: door.as_deref(), port: 47_380, address: "duel.example.com" };
                    let p = lounge_probe::read(&came, &asked);
                    out.push(json!(format!("{} {}", p.verdict.name(), hex_text(&p.words))));
                }
            }
            packed(out)
        }
        "installs" => {
            let os = |t: &String| match t.as_str() {
                "WINDOWS" => DesktopOs::Windows,
                "MAC" => DesktopOs::Mac,
                "LINUX" => DesktopOs::Linux,
                _ => DesktopOs::Android,
            };
            let one = |t: &String| json!(lounge_probe::install_line(os(t)).map(hex_text));
            words(input, "systems").iter().map(one).collect()
        }
        "tokens" => json!(words(input, "texts").iter().map(|t| tunnel_token::extract(t)).collect::<Vec<_>>()),
        "spends" => {
            let one = |t: &String| {
                let s: AiSpend = from_text(t);
                ["day 1", "day 2", ""].map(|d| {
                    let on = AiSpend::on(&s, d);
                    let added = [-5, 0, 7].map(|n| s.add(d, n).tokens);
                    let spent = [-1, 0, 499, 500, 501].map(|cap| s.spent(d, cap));
                    format!("AiSpend(day={}, tokens={}) {added:?} {spent:?}", on.day, on.tokens)
                })
            };
            json!(words(input, "spends").iter().flat_map(one).collect::<Vec<_>>())
        }
        op => panic!("no such question: {op}"),
    }
}

// ---- lounge-table ---------------------------------------------------------------------------------------------------

const VIEWERS: [Viewer; 4] =
    [Viewer::Seat(0), Viewer::Seat(1), Viewer::Watcher { public_only: false }, Viewer::Watcher { public_only: true }];

fn session(input: &Value) -> Result<Value, Thrown> {
    let cards = Cards::of(input);
    let mut t = RoomTable::new(game(field(input, "game")));
    let mut answers = Vec::new();
    for (k, step) in (0_i64..).zip(list(input, "steps")) {
        let from = t.game.cursor;
        let seat = small(&step[1]);
        let fine = |table: RoomTable| Made { table, refused: None };
        let made = match step[0].as_str().expect("a step") {
            "intent" => {
                let w = duel_wire::decode(step[2].as_str().expect("a message")).expect("an intent");
                let Wire::Intent(w) = w else { panic!("no intent") };
                let person = Provenance { eyes: Some("both".to_string()), ..Provenance::default() };
                t.intent(seat, &w, 50 + k, &if k % 3 == 0 { ai(Some(seat)) } else { person }, None)?
            }
            "windows" => fine(t.set_windows(seat, step[2].as_str().expect("a setting"))),
            "ask" => fine(t.ask_take_back(seat)),
            "answer" => t.answer_take_back(seat, step[2] == json!(true))?,
            other => panic!("no such step: {other}"),
        };
        let same = made.table.game.shared_with(&t.game);
        t = made.table;
        let mut told = Vec::new();
        for v in VIEWERS {
            let u = t.update(v, from, &cards)?;
            told.push(short(&duel_wire::encode(&Wire::Update(u)).expect("writes")));
        }
        let waits = said(t.game.state.window.as_ref().map(|w| w.responder));
        let [zero, one] = &t.windows;
        let last = said(t.game.last_move().map(|e| e.i));
        let at = format!("{same} {last} {zero} {one} {} {} {waits}", said(t.take_back_from), t.game.cursor);
        answers.push(json!([made.refused, at, told]));
    }
    let mut lines = Vec::new();
    for v in VIEWERS {
        let all = t.lines(v, 0, &cards)?;
        let one = |l: &duel_wire::Line| format!("{} {} {} {} {} {}", l.i, said(l.seat), l.turn, l.at, l.chat, l.text);
        lines.push(hex_text(&all.iter().map(one).collect::<Vec<_>>().join("\n")));
    }
    Ok(json!({ "answers": answers, "record": hex_text(&record_text(&t.game)), "lines": lines }))
}

fn memo(v: &Value) -> RoomAiMemo {
    let failures = list(v, "failures");
    let read = list(v, "read");
    RoomAiMemo {
        turn: int(v, "turn"),
        play_cues: int(v, "playCues"),
        stalls: int(v, "stalls"),
        turn_cues: int(v, "turnCues"),
        failures: [small(&failures[0]), small(&failures[1])],
        tokens: whole(field(v, "tokens")),
        read: [0, 1].map(|i| read[i].as_u64().map(|n| usize::try_from(n).expect("a place"))),
    }
}

fn memo_text(m: &RoomAiMemo) -> String {
    let failures = m.failures.map(|n| n.to_string()).join("/");
    let read = m.read.map(said).join("/");
    format!("{} {} {} {} {failures} {} {read}", m.turn, m.play_cues, m.stalls, m.turn_cues, m.tokens)
}

fn does_text(t: &Does) -> String {
    let actions: Vec<String> = t.actions.iter().map(text_of).collect();
    format!("{} {} | {}", t.seat, actions.join(", "), said(t.note.as_ref()))
}

fn next_text(n: &Next) -> String {
    match n {
        Next::Wait => "wait".to_string(),
        Next::Over { winner, how } => format!("over {} {how}", said(*winner)),
        Next::Table(t) => format!("table {}", does_text(t)),
        Next::Cue { seat, kind } => format!("cue {seat} {}", kind.name()),
    }
}

const KINDS: [CueKind; 6] =
    [CueKind::Choose, CueKind::Play, CueKind::Respond, CueKind::Chain, CueKind::Resolve, CueKind::Answer];

fn after(input: &Value, all: &[MatchRules], memos: &[RoomAiMemo]) -> Value {
    let before = game(field(input, "before"));
    let mut out = Vec::new();
    for g in list(input, "after").iter().map(game) {
        for kind in KINDS {
            for seat in [0, 1] {
                let down = Some("the provider is down".to_string());
                for (moves, failed, tokens) in [(0, None, 5), (2, down, 0), (2, None, 7)] {
                    let cued = Cued { seat, kind, moves, failed, tokens };
                    for r in all {
                        for (_, m) in memos.iter().enumerate().filter(|(k, _)| *k != 2) {
                            let (m, table) = room_ai::after(&before, &g, &cued, m, r);
                            out.push(json!(format!("{} > {}", memo_text(&m), said(table.as_ref().map(does_text)))));
                        }
                    }
                }
            }
        }
    }
    packed(out)
}

/// `lounge-table`.
pub fn lounge_table(input: &Value) -> Value {
    let all = || -> (Vec<MatchRules>, Vec<RoomAiMemo>) {
        (list(input, "rules").iter().map(rules).collect(), list(input, "memos").iter().map(memo).collect())
    };
    match text(input, "op") {
        "session" => or(session(input)),
        "start" => or((|| {
            let t = RoomTable::start(&read(field(input, "header")), whole(field(input, "at")))?;
            let mut out = vec![hex_text(&record_text(&t.game)), t.secret().to_string()];
            out.extend(VIEWERS.map(|v| said(v.sight())));
            out.push(PUBLIC.to_string());
            Ok(json!(out))
        })()),
        "next" => {
            let g = game(field(input, "game"));
            let (all, memos) = all();
            let mut out = Vec::new();
            for held in [&[][..], &[0], &[1], &[0, 1]] {
                for r in &all {
                    out.extend(memos.iter().map(|m| or(room_ai::next(&g, held, m, r).map(|n| json!(next_text(&n))))));
                }
            }
            json!({ "passed": room_ai::passed_on_top(&g), "next": packed(out) })
        }
        "after" => {
            let (all, memos) = all();
            after(input, &all, &memos)
        }
        "system" => {
            let mut out = vec![
                held(&lounge_talk::system("Ai", "kai", None)),
                held(&lounge_talk::system("Ai", "kai", Some("South"))),
            ];
            out.extend(lounge_talk::TOOLS.map(str::to_string));
            out.extend([lounge_talk::KEEP, lounge_talk::MAX_ASK, lounge_talk::RECENT].map(|n| n.to_string()));
            json!(out)
        }
        "question" => or((|| {
            let cards = Cards::of(input);
            let g = Some(field(input, "game")).filter(|g| !g.is_null()).map(game);
            let laid = field(input, "whole") == &json!(true);
            let mut out = Vec::new();
            for sight in [PUBLIC, 0, 1] {
                for q in words(input, "texts") {
                    let said = lounge_talk::cue("One", &q, g.as_ref(), sight, &cards)?;
                    out.push(json!(if laid && q.is_empty() { said } else { held(&said) }));
                }
                let told = g.as_ref().map(|g| lounge_talk::table(g, sight, &cards)).transpose()?;
                out.push(json!(told.map(|t| held(&t))));
            }
            Ok(json!(out))
        })()),
        "visible" => {
            let entries: Vec<TalkEntry> = words(input, "entries").iter().map(|t| from_text(t)).collect();
            let one = |m: &String| {
                let seen = lounge_talk::visible(&entries, m);
                seen.iter().map(|e| e.text.clone()).collect::<Vec<_>>().join(", ")
            };
            json!(words(input, "members").iter().map(one).collect::<Vec<_>>())
        }
        op => panic!("no such question: {op}"),
    }
}
