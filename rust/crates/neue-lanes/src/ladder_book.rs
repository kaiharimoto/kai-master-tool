//! Test scores' ladder as it is kept, played, said and judged: the lane `ladder-book`, in the shapes
//! `ParityLadderBook.kt` wrote Kotlin's answers.

use std::rc::Rc;

use neue_core::duel::Thrown;
use neue_core::duel::search::ladder::bench;
use neue_core::duel::search::ladder::ladder::{self as ladder_of, LadderBook, LadderGame, LadderMatch, LadderRoster};
use neue_core::duel::search::ladder::ladder_ratings::{self as ratings};
use neue_core::duel::search::ladder::ladder_run::{self, Playing};
use neue_core::duel::search::ladder::ladder_words;
use neue_core::duel::search::search_version::{self, GateRecord, SearchVersion};
use neue_core::duel::search::value_proposal;
use serde_json::{Value, json};

use neue_parity::Within;

/// What a sign test's chance is held within: `search-ratings`' own tolerance, set there before it first ran.
const RATINGS: Within = Within { relative: 1e-9, absolute: 1e-12 };

fn field<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or(&Value::Null)
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    field(v, key).as_str().expect("a text")
}

fn int(v: &Value, key: &str) -> i32 {
    field(v, key).as_i64().and_then(|n| i32::try_from(n).ok()).expect("a whole number")
}

fn words(v: &Value, key: &str) -> Vec<String> {
    field(v, key).as_array().expect("a list").iter().map(|s| s.as_str().expect("a text").to_string()).collect()
}

fn double(v: &Value) -> Option<f64> {
    v.as_str().map(|s| f64::from_bits(u64::from_str_radix(s, 16).expect("a double's bits")))
}

fn versions(input: &Value) -> Vec<SearchVersion> {
    words(input, "versions").iter().map(|t| search_version::decode(t).expect("a version")).collect()
}

fn book(input: &Value) -> LadderBook {
    ladder_of::read(text(input, "book")).expect("a ladder")
}

fn play(input: &Value) -> Result<Value, Thrown> {
    let m =
        LadderMatch { seed: ladder_of::seed_of(int(input, "seed")).expect("a seed"), players: words(input, "players") };
    let (roster, kit) = (LadderRoster::built_in(), bench::kit());
    let with = Playing { roster: &roster, kit: &kit, now: Rc::new(|| 5), stop: Rc::new(|| false) };
    let game = ladder_run::play(&m, &with)?.expect("never stopped");
    let join = |xs: &[i32]| xs.iter().map(ToString::to_string).collect::<Vec<_>>().join(",");
    let seats = ladder_run::seats(&m, &roster)?;
    let seat = |s: &neue_core::duel::matches::match_table::MatchSeat| {
        let id = s.deck_id.clone().unwrap_or_else(|| "null".to_string());
        let (main, extra) = (join(&s.main), join(&s.extra));
        format!("{}|{id}|{}|{main}|{extra}|{}|{}|{}", s.name, s.deck_name, s.connection, s.model, s.no_brain)
    };
    Ok(json!({
        "game": ladder_of::encode(&LadderBook::default().with(game)),
        "seats": seats.iter().map(seat).collect::<Vec<_>>(),
    }))
}

fn judged(input: &Value) -> Value {
    let at = field(input, "at").as_i64().expect("a time");
    let out = ladder_words::judge(&book(input), &versions(input), &bench::print(&bench::kit()), at);
    let one = |v: SearchVersion| {
        let p = v.verdict.as_ref().map_or(-1.0, |g| g.p);
        let verdict = v.verdict.clone().map(|g| GateRecord { p: 0.0, ..g });
        json!({ "version": search_version::encode(&SearchVersion { verdict, ..v }).expect("it writes"), "p": neue_parity::near(p, RATINGS) })
    };
    out.into_iter().map(one).collect()
}

fn proposed(input: &Value) -> Value {
    let from = search_version::decode(text(input, "from")).expect("a version");
    let weights = field(input, "weights").as_array().expect("weights").iter().map(|x| double(x).expect("a double"));
    let weights: Vec<(String, f64)> = words(input, "names").into_iter().zip(weights).collect();
    let (hold, chance) = (double(field(input, "hold")), field(input, "chance").as_bool());
    match value_proposal::of(&from, &weights, hold, chance, text(input, "why")) {
        Ok(v) => json!({ "version": search_version::encode(&v).expect("it writes"), "refused": null }),
        Err(why) => json!({ "version": null, "refused": why }),
    }
}

/// The game every kept ladder is given one more of.
fn another() -> LadderGame {
    LadderGame {
        seed: 3,
        players: vec!["a".to_string(), "b".to_string()],
        winner: Some(1),
        how: "lp".to_string(),
        turns: 6,
        bench: bench::print(&bench::kit()),
        at: 0,
        pairing: ladder_of::PAIRING,
    }
}

/// `ladder-book`.
pub fn ladder_book(input: &Value) -> Value {
    match text(input, "op") {
        "book" => {
            let (t, print) = (text(input, "text"), bench::print(&bench::kit()));
            let read = ladder_of::read(t);
            let size = |n: Option<usize>| n.map_or(-1, |n| i32::try_from(n).expect("a few"));
            json!({
                "read": read.as_ref().map(ladder_of::encode),
                "with": read.as_ref().map(|b| ladder_of::encode(&b.with(another()))),
                "decoded": ladder_of::encode(&ladder_of::decode(t)),
                "on": size(read.as_ref().map(|b| b.on(&print).len())),
                "earlier": size(read.as_ref().map(|b| b.earlier_pairing().len())),
            })
        }
        "version" => json!(
            search_version::decode(text(input, "text")).as_ref().map(|v| search_version::encode(v).expect("it writes"))
        ),
        "names" => json!([
            ladder_of::FILE,
            search_version::FOLDER,
            search_version::file(0),
            search_version::file(12),
            ladder_run::TURNS.to_string(),
            neue_core::kotlin::double_to_string(value_proposal::MAX_WEIGHT),
        ]),
        "play" => play(input).unwrap_or_else(|_| json!({ "throws": true })),
        "judge" => judged(input),
        "propose" => proposed(input),
        _ => {
            let (roster, kit) = (LadderRoster::new(versions(input)), bench::kit());
            let r = ratings::reading(&book(input), &roster, &bench::print(&kit));
            let puzzles = field(input, "puzzles").as_array().map(|p| {
                let n = |i: usize| p[i].as_i64().and_then(|n| i32::try_from(n).ok()).expect("a count");
                (n(0), n(1))
            });
            json!(ladder_words::of(&r, &roster, puzzles, int(input, "count")))
        }
    }
}
