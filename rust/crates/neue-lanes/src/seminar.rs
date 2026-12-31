//! R6.4b's `seminars`, in the shapes `ParityAiSeminar.kt` wrote Kotlin's answers.

use std::cell::Cell;

use neue_core::ai::seminar::resample_16k::{self, Resample16k};
use neue_core::ai::seminar::seminar::{self, Seminar, SeminarEvent, SpeechSegment};
use neue_core::ai::seminar::seminar_duel_watch::SeminarDuelWatch;
use neue_core::ai::seminar::seminar_listening::{self, Raw};
use neue_core::ai::seminar::seminar_log::{self, SeminarLog};
use neue_core::ai::seminar::seminar_recorder::{self, SeminarRecorder};
use neue_core::ai::seminar::{seminar_codec, seminar_recovery, seminar_search, seminar_timeline};
use neue_core::duel::log::{DuelCodec, DuelEntry, DuelGame};
use neue_core::duel::state::DuelState;
use neue_core::duel::verbs::{CardKind, DuelCardInfo, DuelCatalog};
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::model::deck::DeckSection;
use neue_parity::double_bits;
use serde_json::{Map, Value, json};

use crate::course::{field, flag, int, list, long, maybe, size, text, words};

fn kept(text: &str) -> Seminar {
    seminar_codec::read(Some(text)).expect("a seminar")
}

fn written(s: &Seminar) -> Value {
    json!(seminar_codec::write(s).expect("a seminar is written"))
}

fn references(refs: &[(String, String)]) -> Value {
    Value::Object(refs.iter().map(|(k, v)| (k.clone(), json!(v))).collect::<Map<_, _>>())
}

fn event(e: &SeminarEvent) -> Value {
    json!({ "at": e.at, "kind": e.kind, "words": e.words, "refs": references(&e.refs.0) })
}

fn speeches(xs: &[SpeechSegment]) -> Value {
    xs.iter().map(|s| json!([s.from, s.to, s.text])).collect()
}

fn number(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("not a number: {v}"))
}

fn speeches_at(input: &Value, key: &str) -> Vec<SpeechSegment> {
    list(input, key)
        .iter()
        .map(|s| SpeechSegment { from: number(&s[0]), to: number(&s[1]), text: s[2].as_str().expect("text").into() })
        .collect()
}

fn deck_at(input: &Value, key: &str) -> Deck {
    let section = |i: usize| {
        list(input, key)[i]
            .as_array()
            .expect("a section")
            .iter()
            .map(|c| CardId(i32::try_from(number(c)).expect("a card")))
            .collect()
    };
    Deck { main: section(0), extra: section(1), side: section(2) }
}

// ---- the log and the recorder ------------------------------------------------------------------------------------

fn log(input: &Value) -> Value {
    let full = flag(input, "full");
    let filler = if full { seminar_log::MOST - 1 } else { 0 };
    let mut l = SeminarLog::new(vec![SeminarEvent::new(-100_000, "filler", "", &[]); filler]);
    let took: Vec<bool> = list(input, "doings")
        .iter()
        .map(|d| match text(d, "do") {
            "add" => l.add(SeminarEvent::new(
                long(d, "at"),
                text(d, "kind"),
                text(d, "words"),
                &[(seminar::CARD, text(d, "card"))],
            )),
            _ => l.deck_edit(
                long(d, "at"),
                int(d, "card"),
                text(d, "name"),
                text(d, "section"),
                int(d, "before"),
                int(d, "after"),
            ),
        })
        .collect();
    json!({
        "events": l.events()[filler..].iter().map(event).collect::<Vec<_>>(), "dropped": l.dropped(), "took": took,
    })
}

fn name_of(card: CardId) -> Option<String> {
    let name = match card.0 {
        900_000_001 => "Paper Lantern",
        900_000_002 => "Moth \"C\"",
        900_000_003 => "Heron",
        _ => return None,
    };
    Some(name.to_string())
}

fn recorded(input: &Value) -> Value {
    let now = Cell::new(0);
    let mut r = SeminarRecorder::new("s1", "d1", "Lanterns", "p1", Box::new(|| now.get()));
    let mut along = Vec::new();
    for o in list(input, "ops") {
        now.set(long(o, "at"));
        match text(o, "do") {
            "start" => r.start(),
            "pause" => r.pause(),
            "resume" => r.resume(),
            "mark" => r.mark(o.get("words").and_then(Value::as_str)),
            "page" => r.page(text(o, "words")),
            "deck" => r.deck(&deck_at(o, "before"), &deck_at(o, "after"), &name_of),
            "event" => r.add(text(o, "kind"), text(o, "words"), &[(seminar::CARD, text(o, "card"))]),
            "sound" => r.sound_from = long(o, "from"),
            other => panic!("no op {other:?}"),
        }
        along.push(json!([r.running(), r.paused(), r.elapsed()]));
    }
    let said = vec![SpeechSegment { from: 1, to: 2, text: " as said ".to_string() }];
    json!({ "along": along, "seminar": written(&r.finish(said)), "bare": written(&r.finish(Vec::new())) })
}

// ---- the duel ----------------------------------------------------------------------------------------------------

struct Pool;

impl DuelCatalog for Pool {
    fn info(&self, code: i32) -> Option<DuelCardInfo> {
        (code % 5 != 0).then(|| DuelCardInfo::new(&format!("Heron {}", code - 900_000_000), CardKind::Monster))
    }
}

/// A table in a few numbers: enough to know which one a move's words were asked of.
fn mark(s: &DuelState) -> String {
    let taken = |zones: &[Option<i32>]| zones.iter().filter(|z| z.is_some()).count();
    let seats: Vec<String> = s
        .seats
        .iter()
        .map(|t| {
            let (hand, deck, gy) = (t.hand.len(), t.deck.len(), t.gy.len());
            format!("{},{hand},{deck},{gy},{},{}", t.lp, taken(&t.monsters), taken(&t.spells))
        })
        .collect();
    format!("{} {} {} {}", seats.join("/"), s.phase.serial_name(), s.active, s.turn)
}

fn watch(input: &Value) -> Value {
    let said = field(input, "words");
    let mut w = SeminarDuelWatch::default();
    let heard: Value = list(input, "looks")
        .iter()
        .map(|l| {
            let game =
                maybe(l, "game").map(|t| DuelGame::of(&DuelCodec::decode(t).expect("a duel")).expect("a duel's fold"));
            let seat = int(l, "seat");
            let id = game.as_ref().map_or(String::new(), |g| g.header.id.clone());
            // Kotlin's words for that entry, from that seat, between those tables, and for nothing else.
            let say = |before: &DuelState, after: &DuelState, e: &DuelEntry, viewer: i32| {
                let key = format!("{id} {} {viewer} {} > {}", e.i, mark(before), mark(after));
                said.get(&key).and_then(Value::as_str).map_or(format!("never said: {key}"), str::to_string)
            };
            let heard = if text(l, "how") == "adopt" {
                w.adopt(game.as_ref(), seat, &Pool)
            } else {
                w.read(game.as_ref(), seat, &Pool, &say).expect("no throw")
            };
            heard
                .iter()
                .map(|s| json!({ "kind": s.kind, "words": s.words, "refs": references(&s.refs) }))
                .collect::<Value>()
        })
        .collect();
    // Every made duel's seed begins so: it is the duel's secret, and no seminar holds it.
    assert!(!heard.to_string().contains("7712039645"), "the duel's seed was told");
    heard
}

// ---- the sound ---------------------------------------------------------------------------------------------------

fn sound(input: &Value) -> Value {
    match text(input, "op") {
        "resample" => {
            let blocks: Vec<Vec<i16>> = list(input, "blocks")
                .iter()
                .map(|b| {
                    let block = b.as_array().expect("a block");
                    block.iter().map(|s| i16::try_from(number(s)).expect("a sample")).collect()
                })
                .collect();
            let Some(mut r) = Resample16k::new(int(input, "rate")) else { return Value::Null };
            let mut out: Vec<Vec<i16>> = blocks.iter().map(|b| r.push(b)).collect();
            out.push(r.flush());
            out.push(r.flush());
            out.push(r.push(&blocks[3]));
            json!(out)
        }
        "levels" => {
            let samples: Vec<f32> = list(input, "samples")
                .iter()
                .map(|s| f32::from(i16::try_from(number(s)).expect("a sample")) / 1000.0)
                .collect();
            seminar_listening::levels(&samples).into_iter().map(double_bits).collect()
        }
        "cut" => {
            let mut levels = vec![0.09; size(input, "n")];
            for dip in list(input, "dips") {
                if let Some(l) = usize::try_from(number(&dip[0])).ok().and_then(|at| levels.get_mut(at)) {
                    *l = f64::from(i32::try_from(number(&dip[1])).expect("a level")) / 100.0;
                }
            }
            json!(seminar_listening::cut(&levels, flag(input, "ended")))
        }
        "heard" => {
            let levels: Vec<f64> = list(input, "levels")
                .iter()
                .map(|l| f64::from(i32::try_from(number(l)).expect("a level")) / 1000.0)
                .collect();
            json!(seminar_listening::heard(&levels))
        }
        "place" => {
            let raw: Vec<Raw> = list(input, "raw")
                .iter()
                .map(|r| Raw { t0: number(&r[0]), t1: number(&r[1]), text: r[2].as_str().expect("text").into() })
                .collect();
            speeches(&seminar_listening::place(long(input, "start"), long(input, "end"), &raw))
        }
        "invented" => json!(seminar_listening::invented(text(input, "text"))),
        "merge" => {
            let (kept, added, at) = (speeches_at(input, "kept"), speeches_at(input, "added"), long(input, "at"));
            json!([
                speeches(&seminar_listening::merge(&kept, at, &added)),
                speeches(&seminar_listening::with_tail(&kept, &added, at))
            ])
        }
        op => panic!("no op {op:?}"),
    }
}

// ---- the timeline ------------------------------------------------------------------------------------------------

fn timeline(input: &Value) -> Value {
    match text(input, "op") {
        "timeline" => {
            let (s, from, to) = (kept(text(input, "seminar")), long(input, "from"), long(input, "to"));
            let lines: Vec<Value> =
                seminar_timeline::lines(&s, from, to).iter().map(|l| json!([l.at, l.text])).collect();
            json!({ "lines": lines, "render": seminar_timeline::render(&s, from, to) })
        }
        "chunks" => seminar_timeline::chunks(&kept(text(input, "seminar")), size(input, "most"))
            .iter()
            .map(|c| json!([c.from, c.to, c.text]))
            .collect(),
        "moment" => {
            let ms = long(input, "ms");
            json!([
                seminar_timeline::clock(ms),
                seminar_timeline::moment(ms),
                seminar_timeline::span(ms, ms + 1_000),
                seminar_timeline::span(ms, ms),
                seminar_timeline::span(ms, 0)
            ])
        }
        "flat" => json!(seminar_timeline::flat(text(input, "text"))),
        "area" => json!(seminar_timeline::area(&SeminarEvent::new(0, text(input, "kind"), "", &[]))),
        "search" => {
            let shelf: Vec<Seminar> = words(input, "seminars").iter().map(|t| kept(t)).collect();
            seminar_search::search(&shelf, text(input, "query"), size(input, "most"))
                .iter()
                .map(|h| json!([h.source(), h.seminar, h.deck, h.at.to_string(), h.text, h.score.to_string()]))
                .collect()
        }
        "words" => json!(seminar_search::words(text(input, "text"))),
        "source" => {
            let read = seminar_search::parse(text(input, "source"));
            json!(read.map(|(id, ms)| [id.clone(), ms.to_string(), seminar_search::source(&id, ms)]))
        }
        _ => sound(input),
    }
}

fn constants() -> Value {
    let own = [
        seminar::WHERE,
        seminar::FOLDER,
        seminar::AUDIO,
        seminar::WORKING,
        seminar_search::PREFIX,
        seminar_log::PEAK,
        seminar_recovery::CLOSED,
        seminar::NONE,
        seminar::PARTIAL,
        seminar::DONE,
    ];
    let numbers = [
        seminar::VERSION.to_string(),
        seminar_log::MOST.to_string(),
        seminar_log::BURST_MS.to_string(),
        seminar_log::REPEAT_MS.to_string(),
        seminar_recorder::MANY.to_string(),
        seminar_search::MOST.to_string(),
        seminar_timeline::CHUNK.to_string(),
        resample_16k::RATE.to_string(),
        seminar_listening::RATE.to_string(),
        seminar_listening::FRAME_MS.to_string(),
        seminar_listening::MIN_MS.to_string(),
        seminar_listening::MAX_MS.to_string(),
        kotlin::double_to_string(seminar_listening::SILENT),
    ];
    let texts = seminar::KINDS.iter().chain(&own).map(|t| (*t).to_string());
    json!(texts.chain(numbers).collect::<Vec<_>>())
}

/// `seminars`: the person teaching a deck by doing it, kept, recorded, heard, recovered, read and searched.
pub fn seminars(input: &Value) -> Value {
    match text(input, "op") {
        "kept" => json!(seminar_codec::read(maybe(input, "text")).as_ref().map(written)),
        "paths" => {
            let (deck, id) = (text(input, "deck"), text(input, "id"));
            json!([
                seminar::dir(deck),
                seminar::path(deck, id),
                seminar::audio_dir(deck),
                seminar::audio(deck, id),
                seminar::working(deck, id),
                seminar::duels_dir(deck, id),
                seminar::duel(deck, id, "duel 1")
            ])
        }
        "id" => json!(seminar::id(long(input, "now"), int(input, "salt"))),
        "log" => log(input),
        "edited" => {
            let (before, after) = (int(input, "before"), int(input, "after"));
            json!([
                seminar_log::edit_words("Heron", "Main", before, after),
                seminar_log::tried_words("Heron", "Main", before, after, before)
            ])
        }
        "recorded" => recorded(input),
        "changes" => seminar_recorder::changes(&deck_at(input, "before"), &deck_at(input, "after"))
            .iter()
            .map(|c| {
                json!([
                    c.card.0.to_string(),
                    DeckSection::display_name(c.section),
                    c.before.to_string(),
                    c.after.to_string()
                ])
            })
            .collect(),
        "watch" => watch(input),
        "recovered" => {
            let working = kept(text(input, "working"));
            let out = seminar_recovery::promote(&working, maybe(input, "synced").map(kept).as_ref());
            json!({
                "kept": written(&out), "was": seminar_recovery::interrupted(&working),
                "is": seminar_recovery::interrupted(&out),
            })
        }
        "constants" => constants(),
        _ => timeline(input),
    }
}
