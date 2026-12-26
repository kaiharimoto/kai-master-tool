//! R7.4b's lanes, what Prep reads off files other pages keep, in the shapes `ParityPrepKept.kt` wrote Kotlin's answers:
//! `misplay-drills` and `ledger-records`. A double is its raw bits in hexadecimal.

use neue_core::duel::coach::misplay_drills::{self, Item};
use neue_core::duel::coach::review::{self, ReviewBook};
use neue_core::duel::record::duel_results;
use neue_core::kotlinx::{self, Config};
use neue_core::prep::ledger_record::Record;
use neue_core::prep::matchup_ledger;
use serde_json::{Value, json};

use crate::input::{field, text};

fn texts<'a>(input: &'a Value, key: &str) -> Vec<&'a str> {
    let all = field(input, key).as_array().unwrap_or_else(|| panic!("{key:?} is not a list: {input}"));
    all.iter().map(|t| t.as_str().expect("a text")).collect()
}

fn said(i: &Item) -> Value {
    let mut item = vec![i.key.clone(), i.replay.clone(), i.at.to_string(), i.seat.to_string()];
    item.extend([format!("{:?}", i.mark).to_uppercase(), i.mark.sign().to_string(), i.mark.words().to_string()]);
    item.extend([i.turn.to_string(), i.phase.clone(), i.played.clone(), i.best.clone()]);
    item.extend(i.line.iter().cloned());
    let choice = |c: &misplay_drills::Choice| format!("{}|{:016x}|{}", c.words, c.drop.to_bits(), c.right());
    json!({
        "item": item,
        "question": misplay_drills::question(i, "The \u{201c}first\u{201d} duel"),
        "choices": i.choices.iter().map(choice).collect::<Vec<_>>(),
        "verdicts": i.choices.iter().map(|c| misplay_drills::verdict(i, c)).collect::<Vec<_>>(),
    })
}

/// `misplay-drills`: `ReviewCodec`, `ReviewBook.fits`, `Mark` and `MisplayDrills`.
pub fn misplay_drills(input: &Value) -> Value {
    match text(input, "op") {
        "drills" => {
            let books: Vec<ReviewBook> =
                texts(input, "books").into_iter().map(|t| review::decode(t).expect("a review")).collect();
            misplay_drills::items(&books, text(input, "who")).iter().map(said).collect()
        }
        "read" => {
            let read = |t: &str| {
                review::decode(t).map_or(Value::Null, |b| {
                    let prints = |n: i32| ["", "aa11", "bb22"].map(|print| b.fits(n, print).to_string());
                    let fits: Vec<String> = [0, 4, 12, 13].into_iter().flat_map(prints).collect();
                    json!({ "text": review::encode(&b).expect("it writes"), "fits": fits })
                })
            };
            texts(input, "texts").into_iter().map(read).collect()
        }
        other => panic!("no op {other:?}"),
    }
}

/// `ledger-records`: `DuelResultCodec.decode` and `MatchupLedger.fromRecords`.
pub fn ledger_records(input: &Value) -> Value {
    let records: Vec<Record> =
        texts(input, "texts").into_iter().filter_map(duel_results::decode).map(|r| Record::from(&r)).collect();
    let games = matchup_ledger::from_records(&records, text(input, "deck"));
    let whole = Config { encode_defaults: true, ..Config::DEFAULT };
    let written = |g| serde_json::from_str(&kotlinx::encode(g, &whole).expect("no float in it")).expect("a game");
    games.iter().map(written).collect::<Vec<Value>>().into()
}
