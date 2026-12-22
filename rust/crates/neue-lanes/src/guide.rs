//! R6.2's lanes, the guide's book, in the shapes `ParityGuide*.kt` wrote Kotlin's answers: `guide-book`, `guide-home`
//! and `guide-facts`.

use neue_core::ai::report::book::guide_book::{
    self, Block, Blocks, Callout, Cells, Claim, GuideBook, GuideLink, Position, Text,
};
use neue_core::ai::report::book::guide_facts::{self, Asked, Counted, GuideFacts, Need, Row};
use neue_core::ai::report::book::guide_home::{self, GuideHome};
use neue_core::ai::report::book::key_tagline::{self, KeyTagline};
use neue_core::ai::report::book::lookups::{self, Cannons, CardStats, LookupTable};
use neue_core::ai::report::reader_guide::{self, Line, Step};
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::kotlinx::{self, Failure};
use neue_core::sync::sha256::hex_text;
use neue_parity::double_bits;
use serde_json::{Map, Value, json};

pub fn field<'a>(input: &'a Value, key: &str) -> &'a Value {
    input.get(key).unwrap_or_else(|| panic!("the input has no {key:?}: {input}"))
}

pub fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    field(input, key).as_str().unwrap_or_else(|| panic!("{key:?} is not text: {input}"))
}

/// A text that may be null.
pub fn text_or_null<'a>(input: &'a Value, key: &str) -> Option<&'a str> {
    field(input, key).as_str()
}

pub fn words(v: &Value) -> Vec<String> {
    v.as_array().expect("a list").iter().map(|x| x.as_str().expect("text").to_string()).collect()
}

pub fn list(input: &Value, key: &str) -> Vec<String> {
    words(field(input, key))
}

/// A list of texts that may be null.
pub fn list_or_null(input: &Value, key: &str) -> Option<Vec<String>> {
    Some(field(input, key)).filter(|v| !v.is_null()).map(words)
}

pub fn int(v: &Value) -> i32 {
    i32::try_from(v.as_i64().expect("a whole number")).expect("an Int")
}

fn ints(v: &Value) -> Vec<i32> {
    v.as_array().expect("a list").iter().map(int).collect()
}

fn int_or_null(v: &Value) -> Option<i32> {
    if v.is_null() { None } else { Some(int(v)) }
}

pub fn object_of(text: &str) -> Object {
    match json::parse_strict(text).expect("JSON") {
        Element::Object(o) => o,
        other => panic!("not an object: {other:?}"),
    }
}

/// An answer, or that Kotlin's twin threw.
pub fn thrown(answer: Result<Value, Failure>) -> Value {
    answer.unwrap_or_else(|_| json!({ "throws": true }))
}

/// Words of the app's own that name a real card, held by their digest (`ParityGuide.said`).
pub fn said(text: &str) -> Value {
    if ["Cannons", "Simultaneous", "Small World", "Ash on"].iter().any(|n| text.contains(n)) {
        json!({ "sha256": hex_text(text), "units": kotlin::length(text) })
    } else {
        json!(text)
    }
}

/// The made-up cards a case knows, by name.
pub fn stats_of(input: &Value) -> Vec<(String, CardStats)> {
    let text = |v: &Value| v.as_str().map(ToString::to_string);
    field(input, "stats")
        .as_object()
        .expect("the cards")
        .iter()
        .map(|(name, s)| {
            let stats = CardStats {
                frame: text(&s[0]).expect("a frame"),
                level: int_or_null(&s[1]),
                atk: int_or_null(&s[2]),
                def: int_or_null(&s[3]),
                limit: int(&s[4]),
                race: text(&s[5]),
                attribute: text(&s[6]),
            };
            (name.clone(), stats)
        })
        .collect()
}

// ---- guide-book --------------------------------------------------------------------------------------------------------

fn block_facts(b: &Block) -> Value {
    let mut out = Map::new();
    out.insert("id".to_string(), json!(b.id()));
    out.insert("cards".to_string(), json!(b.cards()));
    match b {
        Block::Unknown(_) => {
            out.insert("kind".to_string(), json!(b.kind()));
        }
        Block::Text(t) => {
            out.insert("image".to_string(), json!(t.image_name()));
            out.insert("print".to_string(), json!(t.representative_name()));
        }
        Block::Table(t) => {
            let rows: Vec<Vec<String>> = t.rows.iter().map(|r| t.cards_for(r)).collect();
            out.insert("cardsFor".to_string(), json!(rows));
        }
        Block::Chart(c) => {
            out.insert("computed".to_string(), json!(c.computed()));
        }
        Block::Callout(c) => {
            out.insert("label".to_string(), json!(c.kind_label()));
        }
        Block::Claim(c) => {
            out.insert("label".to_string(), json!(c.kind_label()));
        }
        Block::Stepper(s) => {
            out.insert("field".to_string(), json!(s.position.as_ref().map(|p| p.you.field())));
        }
        _ => {}
    }
    Value::Object(out)
}

fn book_answers(text: Option<&str>) -> Value {
    use neue_core::kotlinx::Typed;
    let Some(book) = guide_book::read(text) else { return Value::Null };
    let written = |b: &GuideBook| thrown(guide_book::write(b).map(|t| json!(t)));
    let again = guide_book::write(&book).map(|t| json!(guide_book::read(Some(&t)).is_some_and(|b| b.same(&book))));
    json!({
        "written": written(&book),
        "again": thrown(again),
        "ids": written(&book.with_ids()),
        "export": written(&guide_book::for_export(&book, guide_book::kept)),
        "exportAll": written(&guide_book::for_export(&book, |_| true)),
        "cards": book.cards(),
        "blockIds": guide_book::block_ids(&book),
        "empty": book.is_empty(),
        "chapters": book.chapters.iter()
            .map(|c| json!([c.written(), guide_book::is_view(c), guide_book::kept(c)])).collect::<Vec<_>>(),
        "blocks": book.chapters.iter().flat_map(|c| &c.sections).flat_map(|s| &s.blocks.0)
            .map(block_facts).collect::<Vec<_>>(),
    })
}

/// Blocks as a section holds them, from the text of each.
pub fn blocks_of(texts: &[String]) -> Blocks {
    let list = format!("[{}]", texts.join(","));
    kotlinx::decode(&list, &guide_book::JSON).expect("a list of blocks reads whatever it holds")
}

fn reader_guide_answers(text: Option<&str>) -> Value {
    reader_guide::read(text).map_or(
        Value::Null,
        |g| json!({ "written": reader_guide::write(&g).expect("no float"), "cards": g.cards(), "empty": g.is_empty() }),
    )
}

fn picture(asset: &str) -> Value {
    let t = Text {
        text: "x".to_string(),
        label: String::new(),
        id: String::new(),
        links: Vec::new(),
        image_asset: asset.to_string(),
        image_alt: String::new(),
        representative_card: "  Alpha Wisp ".to_string(),
    };
    json!([t.image_name(), t.representative_name(), Block::Text(t.clone()).cards()])
}

fn labels_of(kind: &str) -> Value {
    let callout = Callout { text: "x".to_string(), kind: kind.to_string(), card: String::new(), id: String::new() };
    let claim = Claim {
        claim: "x".to_string(),
        kind: kind.to_string(),
        mechanism: String::new(),
        evidence: String::new(),
        consequence: String::new(),
        id: String::new(),
    };
    json!([callout.kind_label(), claim.kind_label()])
}

/// `guide-book`: a book's file read, written, given ids and exported; a block of every kind with each field out or of
/// another shape; and the names, paths, links and labels beside it.
pub fn guide_book(input: &Value) -> Value {
    let each =
        |key: &str, f: &dyn Fn(&str) -> Value| Value::Array(list(input, key).iter().map(|t| f(t)).collect::<Vec<_>>());
    let link = |label: &str, url: &str| GuideLink { label: label.to_string(), url: url.to_string() };
    match text(input, "op") {
        "read" => book_answers(text_or_null(input, "text")),
        "variants" => each("blocks", &|b| {
            let read = blocks_of(&[b.to_string()]);
            json!(kotlinx::encode(&read, &guide_book::JSON).expect("a block is written"))
        }),
        "own" => json!(
            blocks_of(&list(input, "blocks"))
                .0
                .iter()
                .map(|b| kotlinx::encode(b, &guide_book::JSON).expect("a block is written"))
                .collect::<Vec<_>>()
        ),
        "forWrite" => match guide_book::read_for_write(text_or_null(input, "text"), || GuideBook::new("Fresh")) {
            Ok(book) => json!({ "title": book.title }),
            Err(why) => json!({ "refused": why }),
        },
        "slugs" => each("texts", &|t| json!(guide_book::slug(t))),
        "nameKeys" => each("texts", &|t| json!(guide_book::guide_name_key(t))),
        "paths" => each("decks", &|t| json!(guide_book::path(t))),
        "named" => each("texts", &|t| json!(guide_book::named(t))),
        "links" => each("urls", &|u| {
            let l = link(text(input, "label"), u);
            json!([l.safe(), l.youtube_mark()])
        }),
        "linkLabels" => each("labels", &|l| json!(link(l, text(input, "url")).safe())),
        "pictures" => each("assets", &picture),
        "labels" => each("kinds", &labels_of),
        "guide" => reader_guide_answers(text_or_null(input, "text")),
        "hashes" => each("texts", &|t| json!(reader_guide::hash_of(t))),
        other => panic!("no op {other:?}"),
    }
}

// ---- guide-home --------------------------------------------------------------------------------------------------------

/// `guide-home`: a home read, written, edited a field at a time, and why it cannot be used.
pub fn guide_home(input: &Value) -> Value {
    let written = |h: &GuideHome| guide_home::write(h).expect("a finite home");
    match text(input, "op") {
        "problems" => {
            let homes = list(input, "homes");
            json!(homes.iter().map(|h| guide_home::parse(h).expect("a home").problem()).collect::<Vec<_>>())
        }
        "parse" => json!(guide_home::parse(text(input, "text")).map(|h| written(&h))),
        "patch" => {
            let home = guide_home::parse(text(input, "home")).expect("a home");
            let next = guide_home::patch(&home, &object_of(text(input, "fields"))).expect("a finite home");
            next.map_or(Value::Null, |h| json!({ "home": written(&h), "problem": h.problem() }))
        }
        "words" => json!({
            "artwork": guide_home::ARTWORK_CHOICES,
            "sizes": guide_home::SIZES,
            "css": guide_home::CSS_LIMIT,
            "elements": guide_home::ELEMENTS_LIMIT,
            "tags": guide_home::TAGS,
        }),
        other => panic!("no op {other:?}"),
    }
}

// ---- guide-facts -------------------------------------------------------------------------------------------------------

fn counted(c: Counted) -> Value {
    json!([c.favourable, c.total, double_bits(c.p())])
}

fn many(cs: &[(i32, Counted)]) -> Value {
    Value::Array(cs.iter().map(|(n, c)| json!([n, counted(*c)])).collect())
}

fn facts_json(f: &GuideFacts) -> Value {
    json!({
        "deck": f.deck_size,
        "roles": f.roles.iter().map(|r| json!([r.name, r.count, r.fill.name()])).collect::<Vec<_>>(),
        "cells": f.cells,
        "odds": [double_bits(f.start_first), double_bits(f.start_second), double_bits(f.brick)],
        "hands": f.hands.iter()
            .map(|h| json!({ "cards": h.cards, "verdict": h.verdict.label(), "starter": h.starter })).collect::<Vec<_>>(),
        "sides": f.sides.iter()
            .map(|s| json!({ "matchup": s.matchup, "ins": s.ins, "outs": s.outs, "moved": s.moved() })).collect::<Vec<_>>(),
    })
}

fn double(v: &Value) -> f64 {
    let hex = field(v, "bits").as_str().expect("a double's bits");
    f64::from_bits(u64::from_str_radix(hex, 16).expect("a double's bits"))
}

fn hands_answers(asked: &[i32]) -> Value {
    let [c, d, n, k] = asked else { panic!("four numbers: {asked:?}") };
    let (c, d, n, k) = (*c, *d, *n, *k);
    json!({
        "exactly": counted(guide_facts::exactly(k, c, d, n)),
        "atLeast": counted(guide_facts::at_least(k, c, d, n)),
        "none": counted(guide_facts::none(c, d, n)),
        "distribution": guide_facts::distribution(c, d, n).into_iter().map(counted).collect::<Vec<_>>(),
        "sensitivity": many(&guide_facts::sensitivity(c, d, n)),
        "byHand": many(&guide_facts::by_hand(c, d, 5, 10)),
        "byHandFrom": many(&guide_facts::by_hand(c, d, k, n)),
        "both": counted(guide_facts::both(c, k + 2, d, n)),
        "odds": double_bits(guide_facts::odds(c, d, n)),
        "atLeastOne": double_bits(guide_facts::at_least_one(c, d, n)),
    })
}

fn worked_answer(input: &Value) -> Value {
    let asked = ints(field(input, "asked"));
    let [copies, deck, hand, k, other] = asked[..] else { panic!("five numbers: {asked:?}") };
    let a = Asked {
        name: text(input, "name"),
        copies,
        deck,
        hand,
        k,
        other,
        other_name: text(input, "other"),
        one: text_or_null(input, "one"),
    };
    guide_facts::worked(text(input, "kind"), &a).map_or(Value::Null, |w| {
        json!({
            "steps": w.steps.iter().map(|s| json!([s.math, s.words])).collect::<Vec<_>>(),
            "value": w.value,
            "words": w.words,
        })
    })
}

fn cells_of(text: &str) -> Cells {
    match blocks_of(&[text.to_string()]).0.pop() {
        Some(Block::Cells(c)) => c,
        other => panic!("not cells: {other:?}"),
    }
}

fn rows_json(rows: &[Row]) -> Value {
    Value::Array(rows.iter().map(|(n, cards)| json!([n, cards])).collect())
}

fn rows_answer(input: &Value) -> Value {
    let book = guide_book::read(Some(text(input, "book"))).expect("a book");
    let cells = cells_of(text(input, "block"));
    let (main, extra, side) = (list_or_null(input, "main"), list_or_null(input, "extra"), list_or_null(input, "side"));
    let live = field(input, "live");
    let copies = |name: &str| live.get(name).map_or(0, int);
    let rows = guide_facts::deck_rows(&cells, &book, &copies, extra.as_deref(), side.as_deref(), main.as_deref());
    json!({
        "rows": rows_json(&rows),
        "bands": rows_json(&guide_facts::guide_overview_bands(&rows, extra.as_deref(), side.as_deref())),
        "layout": guide_facts::has_guide_layout(&cells),
        "captions": (["Starters", "Side Deck", "none"].map(|n| guide_facts::caption(&cells, n))),
    })
}

fn table_json(t: Option<&LookupTable>) -> Value {
    t.map_or(Value::Null, |t| {
        json!({
            "rows": t.rows_label,
            "cols": t.cols_label,
            "rowHeads": t.row_heads,
            "colHeads": t.col_heads,
            "cells": t.cells.iter()
                .map(|r| r.iter().map(|c| json!([c.main, c.under])).collect::<Vec<_>>()).collect::<Vec<_>>(),
            "key": t.key.iter().map(|k| json!([k.head, k.cards])).collect::<Vec<_>>(),
            "note": said(&t.note),
            "none": said(&t.none),
            "under": said(&t.under),
        })
    })
}

fn cannons_answer(input: &Value, stats: lookups::Stats) -> Value {
    let extra = list(input, "extra");
    let c = Cannons::of(&extra, stats);
    let ranges = field(input, "ranges").as_array().expect("ranges");
    let solved: Vec<Value> = (6..=20)
        .flat_map(|n| (3..=13).map(move |t| (n, t)))
        .filter_map(|(n, t)| c.solve(n, t).map(|(r, f)| json!([n, t, r, f])))
        .collect();
    json!({
        "ranks": c.ranks,
        "levels": c.levels,
        "lone": c.lone,
        "totals": c.totals().map(|(a, b)| json!([a, b])),
        "tables": ranges.iter()
            .map(|r| table_json(lookups::of(lookups::CANNONS, &extra, stats, int_or_null(&r[0]), int_or_null(&r[1])).as_ref()))
            .collect::<Vec<_>>(),
        "other": table_json(lookups::of(lookups::SMALL_WORLD, &extra, stats, None, None).as_ref()),
        "splits": (0..=26)
            .map(|t| c.splits(t).iter().map(|s| json!([[s.n, s.rank, s.level], s.paid, s.needs])).collect::<Vec<_>>())
            .collect::<Vec<_>>(),
        "pairs": (0..=26).map(|n| c.pairs(n)).collect::<Vec<_>>(),
        "solve": solved,
    })
}

fn frames_answer(input: &Value, stats: lookups::Stats) -> Value {
    let c = Cannons::of(&list(input, "extra"), stats);
    let position = text(input, "position").replace("@card", lookups::CARD_NAME);
    let position: Position = kotlinx::decode(&position, &guide_book::JSON).expect("a position");
    let hidden = |cards: &[String]| {
        cards.iter().map(|c| if c == lookups::CARD_NAME { "@card".to_string() } else { c.clone() }).collect::<Vec<_>>()
    };
    let side = |s: Option<&guide_book::BoardSide>| {
        s.map_or(Value::Null, |s| json!([s.hand, hidden(&s.monsters), hidden(&s.spells)]))
    };
    lookups::cannons_frames(&c, &position, text(input, "target"), stats, text(input, "equation")).map_or(
        Value::Null,
        |frames| {
            Value::Array(
                frames
                    .iter()
                    .map(|f| {
                        json!({
                            "words": said(&f.words),
                            "math": f.math,
                            "you": side(f.you.as_ref()),
                            "them": side(f.them.as_ref()),
                            "cards": f.cards,
                            "lit": f.lit,
                        })
                    })
                    .collect(),
            )
        },
    )
}

/// The two tables' cases, each over the made-up cards it is handed.
fn lookup_answers(input: &Value) -> Value {
    let known = stats_of(input);
    let stats = |name: &str| known.iter().find(|(n, _)| n == name).map(|(_, s)| s.clone());
    match text(input, "op") {
        "cannons" => cannons_answer(input, &stats),
        "frames" => frames_answer(input, &stats),
        "ways" => Value::Array(
            lookups::small_world(&list(input, "main"), &stats, &list(input, "targets"))
                .iter()
                .map(|(t, routes)| json!([t, routes.iter().map(|r| json!([r.reveal, r.bridge])).collect::<Vec<_>>()]))
                .collect(),
        ),
        "shared" => json!({
            "shared": known.iter()
                .map(|(_, a)| known.iter().map(|(_, b)| lookups::shared(a, b)).collect::<Vec<_>>()).collect::<Vec<_>>(),
            "kinds": known.iter().map(|(_, s)| json!([s.fusion(), s.xyz(), s.is_monster()])).collect::<Vec<_>>(),
        }),
        other => panic!("no op {other:?}"),
    }
}

/// `guide-facts`: a deck's numbers by role, whole hands and derivations, the printed rows, the cover's line and the
/// tables worked out from the deck.
pub fn guide_facts(input: &Value) -> Value {
    let asked = || field(input, "asked").as_array().expect("a list").iter();
    match text(input, "op") {
        "of" => {
            let guide = reader_guide::read(Some(text(input, "guide"))).expect("a guide");
            let seed = field(input, "seed").as_i64().expect("a seed");
            assert_eq!(guide_facts::SEED, 711_878);
            facts_json(&match list_or_null(input, "deck") {
                None => guide_facts::of_guide(&guide, seed),
                Some(deck) => guide_facts::of(&guide.roles, Some(&deck), &guide.siding, seed),
            })
        }
        "choose" => Value::Array(asked().map(|p| json!(guide_facts::choose(int(&p[0]), int(&p[1])))).collect()),
        "hands" => hands_answers(&ints(field(input, "asked"))),
        "all" => {
            let needs: Vec<Need> = field(input, "needs")
                .as_array()
                .expect("needs")
                .iter()
                .map(|n| Need { size: int(&n[0]), at_least: int(&n[1]) })
                .collect();
            counted(guide_facts::all(&needs, int(field(input, "deck")), int(field(input, "hand"))))
        }
        "shares" => Value::Array(
            asked()
                .map(double)
                .map(|p| {
                    json!([
                        guide_facts::percent(p),
                        guide_facts::decimal(p, 4),
                        guide_facts::decimal(p, 2),
                        guide_facts::decimal(p, 0)
                    ])
                })
                .collect(),
        ),
        "counts" => Value::Array(asked().map(|n| json!(guide_facts::count(n.as_i64().expect("a Long")))).collect()),
        "singulars" => Value::Array(list(input, "asked").iter().map(|n| json!(guide_facts::singular(n))).collect()),
        "theirTurn" => Value::Array(
            list(input, "phases")
                .into_iter()
                .map(|phase| {
                    let step = Step {
                        card: "c".to_string(),
                        action: "a".to_string(),
                        phase,
                        stopped_by: Vec::new(),
                        if_stopped: String::new(),
                    };
                    json!(guide_facts::their_turn(&Line {
                        name: "L".to_string(),
                        note: String::new(),
                        steps: vec![step],
                        end_board: Vec::new(),
                        end_set: Vec::new(),
                    }))
                })
                .collect(),
        ),
        "worked" => worked_answer(input),
        "rows" => rows_answer(input),
        "columns" => Value::Array(
            ints(field(input, "counts"))
                .into_iter()
                .map(|n| {
                    json!([
                        guide_facts::guide_group_columns(n, true),
                        guide_facts::guide_group_columns(n, false),
                        guide_facts::guide_overview_columns(n)
                    ])
                })
                .collect(),
        ),
        "taglines" => {
            let book = guide_book::read(Some(text(input, "book"))).expect("a book");
            let facts = guide_facts::of(&book.roles, None, &[], guide_facts::SEED);
            let lines = field(input, "lines").as_array().expect("lines");
            Value::Array(
                lines
                    .iter()
                    .map(|l| {
                        let l = words(l);
                        let t = KeyTagline { template: l[0].clone(), text: l[1].clone(), value: l[2].clone() };
                        json!({
                            "problem": t.problem(),
                            "shown": t.resolve(&facts).map(|d| json!([d.value, d.text, d.computed])),
                        })
                    })
                    .collect(),
            )
        }
        "templates" => json!(key_tagline::TEMPLATE_WORDS),
        "lookupWords" => json!({ "names": lookups::NAMES, "card": said(lookups::CARD_NAME) }),
        _ => lookup_answers(input),
    }
}
