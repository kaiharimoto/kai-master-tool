//! The duel's words, the line's half (R7.3a): the vocabulary, a card's coordinate, its name heard, the line read, its
//! preview, a question answered and the log's sentences. The shapes are `ParityDuelText.kt`'s.

use std::rc::Rc;

use neue_core::ai::vision::name_match;
use neue_core::ai::voice::hints;
use neue_core::board::board_card::{CardPosition, DuelPhase};
use neue_core::duel::Thrown;
use neue_core::duel::action::{DuelAction, Place};
use neue_core::duel::effects::card_script::FxTag;
use neue_core::duel::effects::script_book::ScriptBook;
use neue_core::duel::log::DuelEntry;
use neue_core::duel::rules::{self, Outcome};
use neue_core::duel::state::{DuelState, PileKind};
use neue_core::duel::text::command::{self, Moves, Parsed, Query, QueryKind};
use neue_core::duel::text::lookup::{self, Lookup, Search, Want};
use neue_core::duel::text::shortcut_line::{ShortcutAnswers, ShortcutAsk};
use neue_core::duel::text::{
    Eyes, answer, coverage, letters, name_score, notation, phonetic, pile_words, position_glyphs, preview,
};
use neue_core::duel::verbs::DuelVerb;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::sync::sha256::hex_text;
use serde_json::{Map, Value, json};

use crate::duel::{field, int, place_word, read, start, text};
use crate::duel_tables::{Cards, actions, actions_in, at_table, or, packed, pile, screaming, words};
use crate::effects::script;

// ---- how an answer is written ---------------------------------------------------------------------------------------

/// `held`: Kotlin's own words, by their digest and length.
pub(crate) fn held(said: &str) -> Value {
    json!(format!("{} {}", hex_text(said), said.encode_utf16().count()))
}

/// `why`: words that hold one of Kotlin's own examples, a real card's name among them, by their digest.
pub(crate) fn why(said: &str) -> Value {
    if ["ash to hand", "arias", "zeus"].iter().any(|real| said.contains(real)) { held(said) } else { json!(said) }
}

fn put(into: &mut Map<String, Value>, key: &str, v: impl Into<Value>) {
    into.insert(key.to_string(), v.into());
}

fn answers_json(a: &ShortcutAnswers) -> Value {
    let mut out = Map::new();
    for (key, list) in [
        ("pick", &a.pick),
        ("target", &a.target),
        ("zone", &a.zone),
        ("option", &a.option),
        ("declare", &a.declare),
        ("pos", &a.pos),
    ] {
        if !list.is_empty() {
            put(&mut out, key, json!(list));
        }
    }
    if !a.order.is_empty() {
        put(&mut out, "order", json!(a.order));
    }
    Value::Object(out)
}

/// `askJson`.
pub(crate) fn ask_json(a: &ShortcutAsk) -> Value {
    match a {
        ShortcutAsk::Use { uid, effect, answers } => {
            json!({ "use": uid, "effect": effect, "answers": answers_json(answers) })
        }
        ShortcutAsk::Resolve { all, answers } => json!({ "all": all, "answers": answers_json(answers) }),
    }
}

fn moves_json(a: &Moves) -> Value {
    let mut out = Map::new();
    put(&mut out, "do", actions(&a.actions));
    put(&mut out, "said", json!(a.said));
    if !a.named.is_empty() {
        put(&mut out, "named", json!(a.named));
    }
    if a.whole {
        put(&mut out, "whole", true);
    }
    Value::Object(out)
}

/// `queryJson`.
pub(crate) fn query_json(q: &Query) -> Map<String, Value> {
    let mut out = Map::new();
    put(&mut out, "asks", screaming(&q.kind));
    if q.theirs {
        put(&mut out, "theirs", true);
    }
    if !q.arg.is_empty() {
        put(&mut out, "arg", json!(q.arg));
    }
    if let Some(uid) = q.uid {
        put(&mut out, "uid", uid);
    }
    out
}

/// `parsedJson`.
pub(crate) fn parsed_json(p: &Parsed) -> Value {
    match p {
        Parsed::Actions(a) => moves_json(a),
        Parsed::Problem(p) => {
            let mut out = Map::new();
            put(&mut out, "no", why(&p.text));
            if !p.choices.is_empty() {
                put(&mut out, "choices", json!(p.choices));
            }
            if let Some(q) = &p.query {
                put(&mut out, "query", json!(q));
            }
            Value::Object(out)
        }
        Parsed::Ruling { code, card, text } => json!({ "ruling": text, "card": card, "code": code }),
        Parsed::Many { parts, lines } => {
            json!({ "many": parts.iter().map(moves_json).collect::<Vec<_>>(), "lines": lines })
        }
        Parsed::Shortcut { ask, said } => json!({ "shortcut": ask_json(ask), "said": said }),
        Parsed::Query(q) => Value::Object(query_json(q)),
        Parsed::Ui(u) => {
            let mut out = Map::new();
            put(&mut out, "ui", screaming(&u.kind));
            if !u.arg.is_empty() {
                put(&mut out, "arg", json!(u.arg));
            }
            if let Some(cue) = &u.cue {
                put(&mut out, "cue", screaming(cue));
            }
            if let Some(uid) = u.uid {
                put(&mut out, "uid", uid);
            }
            if let Some(seat) = u.seat {
                put(&mut out, "seat", seat);
            }
            if let Some(pile) = u.pile {
                put(&mut out, "pile", pile.serial_name());
            }
            Value::Object(out)
        }
    }
}

fn line(v: &Value) -> &str {
    v.as_str().expect("a line")
}

fn bits(v: f32) -> Value {
    json!(format!("{:x}", v.to_bits()))
}

fn float(v: &Value) -> f32 {
    f32::from_bits(u32::from_str_radix(line(v), 16).expect("a float's bits"))
}

// ---- duel-vocabulary ------------------------------------------------------------------------------------------------

/// `duel-vocabulary`: the letters, the piles' words, the line's own, the gestures' typed forms and a position's marks.
pub fn duel_vocabulary(input: &Value) -> Value {
    match text(input, "op") {
        "letters" => {
            let asked = words(input, "words");
            json!({
                "rows": letters::ROWS.iter().map(|r| json!({
                    "letter": r.letter, "verb": screaming(&r.verb), "key": r.key.map(DeskAction::name), "hint": r.hint, "two": r.two_letter(),
                })).collect::<Vec<_>>(),
                "hints": letters::key_hints().iter().map(|(a, b)| format!("{a} {b}")).collect::<Vec<_>>(),
                "keys": letters::keys().iter().map(|(v, a)| format!("{} {}", screaming(v), a.name())).collect::<Vec<_>>(),
                "words": asked.iter().map(|w| json!({
                    "verb": letters::verb(w).map(|v| screaming(&v)), "letter": letters::is_letter(w),
                    "line": command::verb_word(w).map(|v| screaming(&v)), "head": command::is_head(w),
                })).collect::<Vec<_>>(),
            })
        }
        "piles" => json!({
            "entries": pile_words::ENTRIES.iter().map(|e| json!({
                "kind": e.kind.serial_name(), "code": e.code, "names": e.names, "phrases": e.phrases, "bare": e.bare(), "prose": e.prose, "label": e.kind.label(),
            })).collect::<Vec<_>>(),
            "words": words(input, "words").iter().map(|w| json!([
                pile_words::line(w).map(PileKind::serial_name),
                pile_words::random(w).map(|(theirs, k)| format!("{theirs} {}", k.serial_name())),
                pile_words::query(w).map(|q| screaming(&q)),
                pile_words::query_theirs(w),
                pile_words::shuffle(w).map(PileKind::serial_name),
            ])).collect::<Vec<_>>(),
            "prose": PileKind::ENTRIES.iter().flat_map(|k| {
                let random = [(false, false), (false, true), (true, false), (true, true)].map(|(b, d)| pile_words::random_prose(*k, b, d));
                [pile_words::prose(*k).to_string(), pile_words::of(*k).code.to_string()].into_iter().chain(random)
            }).collect::<Vec<_>>(),
        }),
        "line" => json!({
            "verbs": command::verb_words().iter().map(|(w, v)| format!("{w} {}", screaming(v))).collect::<Vec<_>>(),
            "heads": command::heads(),
            "cues": [command::CUE_CATCH_UP, command::CUE_RESPOND],
            "examples": command::EXAMPLES.iter().map(|e| held(e)).collect::<Vec<_>>(),
            "labels": DuelVerb::ENTRIES.iter().map(|v| format!("{} {}", screaming(v), v.label())).collect::<Vec<_>>(),
            "phases": DuelPhase::ENTRIES.iter().map(|p| format!("{} {} {}", screaming(p), p.label(), screaming(&p.next()))).collect::<Vec<_>>(),
        }),
        "coverage" => {
            let asked = words(input, "asked");
            json!({
                "rows": coverage::ROWS.iter().map(|r| {
                    let mut out = Map::new();
                    put(&mut out, "gesture", r.gesture);
                    put(&mut out, "typed", r.typed);
                    if let Some(v) = &r.verb {
                        put(&mut out, "verb", screaming(v));
                    }
                    if let Some(i) = r.intent {
                        put(&mut out, "intent", i);
                    }
                    if !r.needs.is_empty() {
                        put(&mut out, "needs", r.needs);
                    }
                    Value::Object(out)
                }).collect::<Vec<_>>(),
                "intents": coverage::INTENTS,
                "needs": [coverage::NEEDS_CHAIN, coverage::NEEDS_PROPOSAL, coverage::NEEDS_OPENING, coverage::NEEDS_CHOICE, coverage::NEEDS_CHANCE],
                "forVerb": DuelVerb::ENTRIES.iter().map(|v| coverage::for_verb(*v).map(|r| r.typed)).collect::<Vec<_>>(),
                "forIntent": asked.iter().map(|i| coverage::for_intent(i).map(|r| r.typed)).collect::<Vec<_>>(),
            })
        }
        "glyphs" => {
            let sizes: Vec<f32> = field(input, "sizes").as_array().expect("sizes").iter().map(float).collect();
            json!({
                "grid": bits(position_glyphs::GRID), "stroke": bits(position_glyphs::STROKE),
                "sizes": position_glyphs::SIZES.iter().map(|s| bits(*s)).collect::<Vec<_>>(),
                "strokes": sizes.iter().map(|s| bits(position_glyphs::stroke(*s))).collect::<Vec<_>>(),
                "marks": CardPosition::ENTRIES.iter().map(|p| json!({
                    "word": position_glyphs::word(*p), "key": position_glyphs::key(*p),
                    "parts": position_glyphs::of(*p).iter().map(|g| json!([screaming(&g.kind), bits(g.x), bits(g.y), bits(g.w), bits(g.h)])).collect::<Vec<_>>(),
                    "pixels": sizes.iter().map(|px| position_glyphs::pixels(*p, *px).iter().map(|r| json!([bits(r.l), bits(r.t), bits(r.r), bits(r.b), bits(r.w()), bits(r.h())])).collect::<Vec<_>>()).collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
            })
        }
        other => panic!("no op {other:?}"),
    }
}

// ---- duel-notation --------------------------------------------------------------------------------------------------

/// `DuelNotation.Kind.entries`.
const KINDS: [notation::Kind; 9] = {
    use notation::Kind::{Banished, Deck, Emz, Extra, Field, Gy, Hand, Monster, Spell};
    [Hand, Monster, Spell, Emz, Field, Gy, Banished, Extra, Deck]
};

/// `allPlaces`.
fn all_places() -> Vec<Place> {
    use neue_core::duel::state::ZoneKind;
    let mut out = Vec::new();
    for seat in 0..2 {
        for k in ZoneKind::ENTRIES {
            out.extend([0, 1, 4].map(|i| Place::zone(seat, *k, i)));
        }
        for k in PileKind::ENTRIES {
            out.extend([None, Some(0), Some(3), Some(-1)].map(|at| Place::pile(seat, *k, at)));
        }
    }
    out.push(Place::Under(neue_core::duel::action::Under { host: 1, index: -1 }));
    out.push(Place::Void);
    out
}

/// `duel-notation`: a coordinate read, said and asked of a table.
pub fn duel_notation(input: &Value) -> Value {
    match text(input, "op") {
        "parse" => words(input, "words")
            .iter()
            .map(|w| {
                notation::parse(w).map_or(Value::Null, |c| {
                    json!([
                        c.to_string(),
                        c.mine,
                        screaming(&c.kind),
                        c.index,
                        notation::label(&c),
                        notation::spoken(&c),
                        place_word(Some(notation::to_place(&c, 0))),
                        place_word(Some(notation::to_place(&c, 1))),
                    ])
                })
            })
            .collect(),
        "zones" => {
            let texts = |list: Vec<notation::Coord>| json!(list.iter().map(ToString::to_string).collect::<Vec<_>>());
            json!({
                "zones true": texts(notation::zones(true)), "piles true": texts(notation::piles(true)),
                "zones false": texts(notation::zones(false)), "piles false": texts(notation::piles(false)),
                "made": KINDS.iter().flat_map(|k| [true, false].map(|mine| (*k, mine))).flat_map(|(k, mine)| {
                    [None, Some(0), Some(4), Some(9), Some(10)].map(|i| {
                        let c = notation::Coord { mine, kind: k, index: i };
                        let place = place_word(Some(notation::to_place(&c, 1)));
                        format!("{c} | {} | {} | {place}", notation::label(&c), notation::spoken(&c))
                    })
                }).collect::<Vec<_>>(),
                "within": json!([true, false].map(|mine| notation::zones(mine).iter().map(|z| z.index).collect::<Vec<_>>())),
                "kinds": KINDS.iter().map(|k| json!([screaming(k), k.short(), k.pile().map(PileKind::serial_name), k.on_field()])).collect::<Vec<_>>(),
                "places": all_places().iter().map(|p| json!([notation::slot_coord(p, 0), notation::slot_coord(p, 1)])).collect::<Vec<_>>(),
            })
        }
        "table" => {
            let s = start(input);
            let secret = field(input, "secret").as_i64().expect("a secret");
            let asked = words(input, "words");
            (0..2)
                .map(|viewer| {
                    json!({
                        "at": asked.iter().map(|w| notation::at_word(&s, w, viewer, secret).expect("no throw")).collect::<Vec<_>>(),
                        "coords": s.cards.uids().iter().map(|u| notation::coord_of(&s, *u, viewer, secret)).collect::<Vec<_>>(),
                        "hands": (0..2).map(|seat| notation::hand_order(&s, seat, viewer, secret)).collect::<Vec<_>>(),
                    })
                })
                .collect()
        }
        other => panic!("no op {other:?}"),
    }
}

// ---- duel-names -----------------------------------------------------------------------------------------------------

/// `scores`: every score that is not 0, by its place.
fn scores(list: impl Iterator<Item = f64>) -> Value {
    list.enumerate().filter(|(_, d)| *d != 0.0).map(|(i, d)| json!(format!("{i} {:x}", d.to_bits()))).collect()
}

/// `duel-names`: a name as it is typed, spelt and sounded, and a transcriber's hint.
pub fn duel_names(input: &Value) -> Value {
    match text(input, "op") {
        "sound" => words(input, "names")
            .iter()
            .map(|n| json!([phonetic::word(n), phonetic::key(n), phonetic::word_keys(n), name_match::normal(n)]))
            .collect(),
        "score" => {
            let heard = words(input, "heard");
            let names = words(input, "names");
            json!({
                "typed": names.iter().map(|n| heard.iter().map(|h| name_score::of(h, n)).collect::<Vec<_>>()).collect::<Vec<_>>(),
                "spelt": names.iter().map(|n| scores(heard.iter().map(|h| name_match::score(h, n)))).collect::<Vec<_>>(),
                "sounds": names.iter().map(|n| scores(heard.iter().map(|h| phonetic::score(h, n)))).collect::<Vec<_>>(),
            })
        }
        "distance" => {
            let pairs = field(input, "pairs").as_array().expect("pairs");
            json!({
                "far": pairs.iter().map(|p| name_match::distance(line(&p[0]), line(&p[1]))).collect::<Vec<_>>(),
                "sure": format!("{:x}", name_match::SURE.to_bits()),
            })
        }
        "nothing" => words(input, "words").iter().map(|w| json!(hints::is_nothing(w))).collect(),
        "prompt" => {
            let names = words(input, "names");
            field(input, "most")
                .as_array()
                .expect("most")
                .iter()
                .map(|m| held(&hints::prompt(&names, usize::try_from(m.as_u64().expect("a size")).expect("a size"))))
                .collect()
        }
        other => panic!("no op {other:?}"),
    }
}

// ---- duel-lookup ----------------------------------------------------------------------------------------------------

fn lookup_json(l: &Lookup) -> Value {
    match l {
        Lookup::One(uid) => json!(uid),
        Lookup::Many(names) => json!(names),
        Lookup::None(m) => {
            let mut out = Map::new();
            put(&mut out, "why", json!(m.why));
            if !m.choices.is_empty() {
                put(&mut out, "choices", json!(m.choices));
            }
            if let Some(q) = &m.query {
                put(&mut out, "query", json!(q));
            }
            Value::Object(out)
        }
    }
}

fn how(v: &Value, secret: i64) -> Search {
    let flag = |key: &str| field(v, key).as_bool().expect("a flag");
    let want = [Want::Any, Want::Hand, Want::Play, Want::Away, Want::Target]
        .into_iter()
        .find(|w| screaming(w) == text(v, "want"))
        .expect("a want");
    Search {
        want,
        from: field(v, "from").as_str().map(pile),
        field_only: flag("field"),
        everywhere: flag("everywhere"),
        secret,
        any_copy: flag("any"),
    }
}

fn looked(ask: &Value, s: &Rc<DuelState>, eyes: Eyes<'_>, asked: &Value) -> Result<Value, Thrown> {
    let query = line(asked);
    if text(ask, "op") == "find" {
        let mut out = Vec::new();
        for from in [None, Some(PileKind::Gy)] {
            for field_only in [false, true] {
                out.push(json!(lookup::find(query, s, eyes.seat, eyes.catalog, from, field_only)?));
            }
        }
        return Ok(packed(out));
    }
    let hows = field(ask, "hows").as_array().expect("hows");
    Ok(packed(
        hows.iter()
            .map(|h| {
                or(lookup::lookup(query, s, eyes.seat, eyes.catalog, &how(h, eyes.secret)).map(|l| lookup_json(&l)))
            })
            .collect(),
    ))
}

/// `duel-lookup`: which card a seat's words mean.
pub fn duel_lookup(input: &Value) -> Value {
    match text(input, "op") {
        "zone" => words(input, "words")
            .iter()
            .map(|w| json!([0, 1].map(|seat| lookup::zone_of(w, seat).map(|z| place_word(Some(Place::Zone(z)))))))
            .collect(),
        _ => at_table(input, &looked),
    }
}

// ---- duel-command ---------------------------------------------------------------------------------------------------

/// The line read at a table, as `parsedJson` writes it: `duel-command`'s and `duel-typed`'s.
pub(crate) fn parsed(ask: &Value, s: &Rc<DuelState>, eyes: Eyes<'_>, asked: &Value) -> Result<Value, Thrown> {
    let read = |any| command::parse(line(asked), s, eyes.seat, eyes.catalog, eyes.secret, any).map(|p| parsed_json(&p));
    if text(ask, "op") == "any" { Ok(json!([read(false)?, read(true)?])) } else { read(false) }
}

/// `duel-command`: a line read.
pub fn duel_command(input: &Value) -> Value {
    match text(input, "op") {
        "clean" => words(input, "lines")
            .iter()
            .map(|t| json!([command::clean(t), command::query_of(t).map(|q| query_json(&q))]))
            .collect(),
        "touched" => {
            let all: Vec<DuelAction> = field(input, "actions").as_array().expect("actions").iter().map(read).collect();
            all.iter()
                .map(|a| json!(command::touched_by(std::slice::from_ref(a))))
                .chain([json!(command::touched_by(&all))])
                .collect()
        }
        _ => at_table(input, &parsed),
    }
}

// ---- duel-preview ---------------------------------------------------------------------------------------------------

/// `previewJson`.
pub(crate) fn preview_json(p: &preview::Preview) -> Value {
    let mut out = Map::new();
    put(&mut out, "ok", p.ok);
    put(&mut out, "words", why(&p.words));
    if !p.actions.is_empty() {
        put(&mut out, "moves", p.actions.len());
    }
    // What `duel-command` holds is what is shown, unless something was stamped into it.
    let read: Vec<&DuelAction> = match &p.parsed {
        Parsed::Actions(a) => a.actions.iter().collect(),
        Parsed::Many { parts, .. } => parts.iter().flat_map(|m| &m.actions).collect(),
        _ => Vec::new(),
    };
    if !p.actions.iter().eq(read) {
        put(&mut out, "do", actions(&p.actions));
    }
    if !p.touched.is_empty() {
        put(&mut out, "touched", json!(p.touched));
    }
    if !p.dest.is_empty() {
        put(&mut out, "dest", p.dest.iter().map(|d| place_word(Some(*d))).collect::<Vec<_>>());
    }
    if let Some(problem) = &p.problem {
        put(&mut out, "problem", why(problem));
    }
    if !p.choices.is_empty() {
        put(&mut out, "choices", json!(p.choices));
    }
    if !p.fixes.is_empty() {
        put(&mut out, "fixes", json!(p.fixes));
    }
    if !p.parts.is_empty() {
        put(&mut out, "parts", p.parts.iter().map(Vec::len).collect::<Vec<_>>());
    }
    let read = match &p.parsed {
        Parsed::Actions(_) => "Actions",
        Parsed::Problem(_) => "Problem",
        Parsed::Ruling { .. } => "Ruling",
        Parsed::Many { .. } => "Many",
        Parsed::Shortcut { .. } => "Shortcut",
        Parsed::Query(_) => "Query",
        Parsed::Ui(_) => "Ui",
    };
    put(&mut out, "read", read);
    Value::Object(out)
}

/// `DuelCommand.QueryKind.entries`.
const QUESTIONS: [QueryKind; 11] = {
    use QueryKind::{Banished, Board, Card, Chain, Deck, Extra, Field, Gy, Hand, Lp, Turn};
    [Hand, Field, Board, Gy, Banished, Extra, Deck, Lp, Chain, Card, Turn]
};

fn previewed(ask: &Value, s: &Rc<DuelState>, eyes: Eyes<'_>, asked: &Value) -> Result<Value, Thrown> {
    match text(ask, "op") {
        "answer" => {
            let (kind, theirs) = line(asked).split_once(' ').expect("a question");
            let kind = QUESTIONS.iter().find(|k| screaming(*k) == kind).expect("a question");
            let q = Query { kind: *kind, theirs: theirs == "true", arg: String::new(), uid: None };
            answer::answer(&q, s, eyes.seat, eyes.catalog, eyes.secret).map(Value::String)
        }
        "card" => {
            let uid = i32::try_from(asked.as_i64().expect("a uid")).expect("an Int");
            Ok(json!(answer::card(s, uid, eyes.seat, eyes.catalog, eyes.secret)))
        }
        "of" => {
            let list = actions_in(asked);
            let mut shown = Vec::new();
            for named in [Vec::new(), command::touched_by(&list)] {
                let moves = Moves { actions: list.clone(), said: "as said".to_string(), named, whole: false };
                shown.push(or(preview::of("as typed", Parsed::Actions(moves), s, eyes).map(|p| preview_json(&p))));
            }
            Ok(packed(shown))
        }
        _ => preview::preview(line(asked), s, eyes).map(|p| preview_json(&p)),
    }
}

/// `duel-preview`: a line's dry run, a question's answer and a card's own words.
pub fn duel_preview(input: &Value) -> Value {
    at_table(input, &previewed)
}

// ---- duel-words -----------------------------------------------------------------------------------------------------

/// `after`: the table `a` leaves, or nothing where it is not made.
fn made(s: &Rc<DuelState>, a: &DuelAction) -> Rc<DuelState> {
    match rules::apply(s, a, None) {
        Ok(Outcome::Ok(next)) => next,
        _ => Rc::clone(s),
    }
}

/// What the log says of `a`, to `viewer`.
fn say(s: &Rc<DuelState>, a: &DuelAction, viewer: Option<i32>, cards: &Cards) -> Value {
    entry_said(s, a, (Some(1), None), &ScriptBook::empty(), viewer, cards)
}

/// What the log says of an entry of `by`'s that used the effect `fx`, whose name is in `book`.
fn entry_said(
    s: &Rc<DuelState>,
    a: &DuelAction,
    (by, fx): (Option<i32>, Option<&FxTag>),
    book: &ScriptBook,
    viewer: Option<i32>,
    cards: &Cards,
) -> Value {
    let next = made(s, a);
    let e = DuelEntry { i: 3, at: 0, seat: by, group: 0, action: a.clone(), by: None, fx: fx.cloned() };
    or(neue_core::duel::text::words::say(s, &next, &e, viewer, cards, book).map(Value::String))
}

/// `said`: to the table and to both seats, once where they are told the same.
fn said(
    s: &Rc<DuelState>,
    a: &DuelAction,
    by: (Option<i32>, Option<&FxTag>),
    book: &ScriptBook,
    cards: &Cards,
) -> Value {
    let each = [None, Some(0), Some(1)].map(|viewer| entry_said(s, a, by, book, viewer, cards));
    if each[0] == each[1] && each[1] == each[2] { each[0].clone() } else { json!(each) }
}

/// `duel-words`: the log's sentences, and the names of seats and places.
pub fn duel_log_words(input: &Value) -> Value {
    use neue_core::duel::text::words as log;
    let read_all =
        |key: &str| -> Vec<DuelAction> { field(input, key).as_array().expect("actions").iter().map(read).collect() };
    match text(input, "op") {
        "say" => {
            let (s, cards, list) = (start(input), Cards::of(input), read_all("actions"));
            let tags: Vec<FxTag> = field(input, "tags").as_array().expect("tags").iter().map(read).collect();
            let draw = DuelAction::Draw(neue_core::duel::action::Draw { seat: 0, n: 1 });
            let scripts: Vec<_> = words(input, "scripts").iter().map(|s| script(s)).collect();
            let (none, book) = (ScriptBook::empty(), ScriptBook::all(&scripts, Rc::new(|code| code)));
            json!({
                "said": list.iter().map(|a| said(&s, a, (Some(1), None), &none, &cards)).collect::<Vec<_>>(),
                "tagged": tags.iter().flat_map(|fx| {
                    [&DuelAction::ChainResolve, &draw].map(|a| said(&s, a, (Some(1), Some(fx)), &none, &cards))
                }).collect::<Vec<_>>(),
                "booked": tags.iter().map(|fx| {
                    said(&s, &DuelAction::ChainResolve, (Some(1), Some(fx)), &book, &cards)
                }).collect::<Vec<_>>(),
                "nobody": list.iter().step_by(7).map(|a| said(&s, a, (None, None), &none, &cards)).collect::<Vec<_>>(),
                "opening": list.iter().filter_map(|a| match a {
                    DuelAction::OpeningRoll(roll) => Some(log::opening(&s, &made(&s, a), roll)),
                    _ => None,
                }).collect::<Vec<_>>(),
            })
        }
        "twin" => {
            let (s, cards, list) = (start(input), Cards::of(input), read_all("actions"));
            let other = start(&json!({ "header": field(input, "twin"), "setup": field(input, "setup") }));
            let viewer = Some(int(input, "seat"));
            list.iter()
                .enumerate()
                .map(|(i, a)| (i, say(&s, a, viewer, &cards), say(&other, a, viewer, &cards)))
                .filter(|(_, a, b)| a != b)
                .map(|(i, a, b)| (i.to_string(), json!([a, b])))
                .collect::<Map<String, Value>>()
                .into()
        }
        "whose" => words(input, "names").iter().map(|n| json!(log::possessive(n))).collect(),
        "places" => {
            let s = start(input);
            let places: Vec<Place> = field(input, "places").as_array().expect("places").iter().map(read).collect();
            json!({
                "names": (-1..3).map(|seat| log::seat_name(&s, seat)).collect::<Vec<_>>(),
                "labels": (0..2).map(|seat| log::seat_label(&s, seat)).collect::<Vec<_>>(),
                "places": places.iter().map(|p| log::place_name(p, &s)).collect::<Vec<_>>(),
                "zones": places.iter().filter_map(|p| match p {
                    Place::Zone(z) => Some(format!("{} | {}", log::zone_name(z, None), log::zone_name(z, Some(&*s)))),
                    _ => None,
                }).collect::<Vec<_>>(),
            })
        }
        "until" => {
            let tags = field(input, "tags").as_array().expect("tags");
            let half = |v: &Value| Some(line(v).to_string()).filter(|t| t != "-");
            json!({
                "untils": words(input, "untils").iter().map(|u| log::until_words(u)).collect::<Vec<_>>(),
                "piles": PileKind::ENTRIES.iter().map(|k| pile_words::prose(*k)).collect::<Vec<_>>(),
                "tags": tags.iter().flat_map(|t| [false, true].map(|v| log::shortcut_tag(half(&t[0]).as_deref(), half(&t[1]).as_deref(), v))).collect::<Vec<_>>(),
            })
        }
        other => panic!("no op {other:?}"),
    }
}
