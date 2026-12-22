//! `ai-line-read`, in the shapes `ParityAiLineRead.kt` wrote Kotlin's answers.

use neue_core::ai::course::course_reading;
use neue_core::ai::playbook::line_read::{self, BoardCard, Cards, Read, Verb, Where};
use neue_core::ai::playbook::mapper_corroboration::{self, Of};
use neue_core::duel::mapper::board_library::{BoardEntry, BoardLibrary};
use neue_core::duel::mapper::board_read::{BoardCards, BoardTraits};
use neue_core::duel::search::ladder::bench;
use serde_json::{Value, json};

use crate::learn::{asked, field, flag, int_of, items, list, text, texts};
use crate::learn_playbook::book;

const VERBS: [(Verb, &str); 8] = [
    (Verb::NormalSummon, "NORMAL_SUMMON"),
    (Verb::Set, "SET"),
    (Verb::Link, "LINK"),
    (Verb::Synchro, "SYNCHRO"),
    (Verb::Xyz, "XYZ"),
    (Verb::Ritual, "RITUAL"),
    (Verb::Fusion, "FUSION"),
    (Verb::Activate, "ACTIVATE"),
];

const PLACES: [(Where, &str); 5] = [
    (Where::Field, "FIELD"),
    (Where::Set, "SET"),
    (Where::Gy, "GY"),
    (Where::Hand, "HAND"),
    (Where::Banished, "BANISHED"),
];

fn verb(v: Option<Verb>) -> Value {
    v.map_or(Value::Null, |v| json!(VERBS.iter().find(|(x, _)| *x == v).expect("a verb").1))
}

fn place(w: Where) -> &'static str {
    PLACES.iter().find(|(x, _)| *x == w).expect("a place").1
}

pub fn ints(v: &Value) -> Vec<i32> {
    items(v).iter().map(int_of).collect()
}

/// A map of numbers by a text key, as Kotlin wrote it.
pub fn codes(v: &Value) -> Vec<(String, i32)> {
    v.as_object().expect("a map").iter().map(|(k, x)| (k.clone(), int_of(x))).collect()
}

fn read(r: &Read) -> Value {
    json!([
        r.needs,
        r.steps.iter().map(|s| json!([s.card, verb(s.verb)])).collect::<Vec<_>>(),
        r.board.iter().map(|b| json!([b.card, place(b.place), b.n])).collect::<Vec<_>>(),
        r.unread,
        r.outside,
        r.set_at_end,
    ])
}

fn piles(v: &Value) -> BoardCards {
    let of = |i: usize| ints(&v[i]);
    BoardCards {
        monsters: of(0),
        set_monsters: of(1),
        spells: of(2),
        set: of(3),
        hand: of(4),
        gy: of(5),
        banished: of(6),
        ..BoardCards::default()
    }
}

fn library(input: &Value) -> BoardLibrary {
    let entry = |v: &Value| BoardEntry {
        key: text(v, "key").to_string(),
        cards: piles(field(v, "cards")),
        traits: BoardTraits::default(),
        lines: Vec::new(),
        starters: list(v, "starters").iter().map(ints).collect(),
        found: 0,
        run: 0,
        stale: flag(v, "stale"),
    };
    let of = texts(input, "of");
    BoardLibrary {
        deck: of[0].clone(),
        library: of[1].clone(),
        boards: list(input, "boards").iter().map(entry).collect(),
        ..BoardLibrary::default()
    }
}

fn corroborate(input: &Value) -> Value {
    let kit = bench::kit();
    let (main, extra) = (ints(field(input, "main")), ints(field(input, "extra")));
    let known = codes(field(input, "byName"));
    let of = Of {
        main: &main,
        extra: &extra,
        kit: &kit,
        by_name: &|n| known.iter().find(|(k, _)| k == n).map(|(_, c)| *c),
        deck_print: text(input, "deck"),
        scripts: text(input, "scripts"),
    };
    let library = library(input);
    let one = |p| mapper_corroboration::find(p, &of, &library).map_or(Value::Null, |f| json!([f.board, f.starter]));
    book(input).entries.iter().map(one).collect()
}

pub fn ai_line_read(input: &Value) -> Value {
    asked(input, answer)
}

fn answer(input: &Value) -> Value {
    match text(input, "op") {
        "mentions" => {
            let names = texts(input, "names");
            texts(input, "texts").iter().map(|t| json!(course_reading::mentions(t, &names))).collect()
        }
        "verbs" => texts(input, "actions").iter().map(|a| verb(line_read::verb(a))).collect(),
        "verbWords" => VERBS.iter().map(|(v, _)| v.words()).chain(PLACES.iter().map(|(w, _)| w.words())).collect(),
        "read" => {
            let deck: Vec<(i32, String)> = field(input, "deck")
                .as_object()
                .expect("a deck")
                .iter()
                .map(|(code, name)| (code.parse().expect("a passcode"), name.as_str().expect("a name").to_string()))
                .collect();
            let pool = codes(field(input, "pool"));
            let spells = ints(field(input, "spells"));
            let cards = Cards {
                deck: &deck,
                by_name: &|n| pool.iter().find(|(k, _)| k == n).map(|(_, c)| *c),
                monster: &|c| !spells.contains(&c),
            };
            book(input).entries.iter().map(|p| read(&line_read::read(p, &cards))).collect()
        }
        "corroborate" => corroborate(input),
        "meets" => {
            let asks: Vec<Vec<BoardCard>> = list(input, "asks")
                .iter()
                .map(|a| {
                    let one = |b: &Value| BoardCard {
                        card: int_of(&b[0]),
                        place: PLACES.iter().find(|(_, n)| b[1] == *n).expect("a place").0,
                        n: int_of(&b[2]),
                    };
                    items(a).iter().map(one).collect()
                })
                .collect();
            let of = |c: &Value| {
                let cards = piles(c);
                asks.iter().map(|a| json!(mapper_corroboration::meets(&cards, a))).collect::<Value>()
            };
            list(input, "cards").iter().map(of).collect()
        }
        op => panic!("no op {op}"),
    }
}
