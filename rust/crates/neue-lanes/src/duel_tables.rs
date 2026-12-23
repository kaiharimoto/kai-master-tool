//! The tables the duel's words are asked on (R7.3a), as `ParityTables.kt` writes them: a header, the actions made on it,
//! a made-up pool, and the lines a seat asks. A table laid to leak has a twin, whose cards the seat cannot see are dealt
//! otherwise, and what the twin answers otherwise is written beside.

use std::collections::HashMap;
use std::fmt::Debug;
use std::rc::Rc;

use neue_core::duel::Thrown;
use neue_core::duel::action::DuelAction;
use neue_core::duel::state::{DuelState, PileKind};
use neue_core::duel::text::Eyes;
use neue_core::duel::verbs::{CardKind, DuelCardInfo, DuelCatalog};
use serde_json::{Map, Value, json};

use crate::duel::{field, int, read, start, text, written};

/// `ParityTables.catalog`: the made-up pool, as the case hands it over.
pub(crate) struct Cards(HashMap<i32, DuelCardInfo>);

impl Cards {
    /// The pool a case's `catalog` holds.
    pub(crate) fn of(input: &Value) -> Self {
        let cards = field(input, "catalog").as_object().expect("a catalog");
        Self(cards.iter().map(|(code, c)| (code.parse().expect("a passcode"), info(c))).collect())
    }
}

impl DuelCatalog for Cards {
    fn info(&self, code: i32) -> Option<DuelCardInfo> {
        self.0.get(&code).cloned()
    }
}

fn info(c: &Value) -> DuelCardInfo {
    let number = |key: &str| c.get(key).and_then(Value::as_i64).map(|n| i32::try_from(n).expect("an Int"));
    let flag = |key: &str| c.get(key).is_some_and(|v| v == &json!(true));
    let kind = *[
        CardKind::Monster,
        CardKind::ExtraMonster,
        CardKind::Spell,
        CardKind::FieldSpell,
        CardKind::Trap,
        CardKind::Token,
    ]
    .iter()
    .find(|k| screaming(*k) == text(c, "kind"))
    .expect("a kind");
    DuelCardInfo {
        atk: number("atk"),
        def: number("def"),
        sub: c.get("sub").and_then(Value::as_str).map(str::to_string),
        link: flag("link"),
        pendulum: flag("pendulum"),
        hand_cost: c.get("handCost").and_then(Value::as_str).map(pile),
        level: number("level"),
        link_rating: number("linkRating"),
        scale: number("scale"),
        xyz: flag("xyz"),
        attribute: c.get("attribute").and_then(Value::as_str).map(str::to_string),
        race: c.get("race").and_then(Value::as_str).map(str::to_string),
        type_line: c.get("typeLine").and_then(Value::as_str).map(str::to_string),
        ..DuelCardInfo::new(text(c, "name"), kind)
    }
}

/// A pile by its Kotlin name.
pub(crate) fn pile(name: &str) -> PileKind {
    *PileKind::ENTRIES.iter().find(|k| k.serial_name() == name).unwrap_or_else(|| panic!("no pile {name:?}"))
}

/// The Kotlin name of an enum's value whose Rust name is the same in the other case: `NoResponse` is `NO_RESPONSE`.
pub(crate) fn screaming(v: &impl Debug) -> String {
    let mut out = String::new();
    for c in format!("{v:?}").chars() {
        if c.is_ascii_uppercase() && !out.is_empty() {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

/// An answer, or that Kotlin throws where this was asked.
pub(crate) fn or(answer: Result<Value, Thrown>) -> Value {
    answer.unwrap_or_else(|_| json!({ "throws": true }))
}

/// `ParityTables.actions`.
pub(crate) fn actions(list: &[DuelAction]) -> Value {
    Value::Array(list.iter().map(written).collect())
}

/// The `setup`'s table, dealt from another header.
fn twin(input: &Value, header: &Value) -> Rc<DuelState> {
    start(&json!({ "header": header, "setup": field(input, "setup") }))
}

/// What is asked of a line at a table: the whole ask, the table, who asks, and the line.
pub(crate) type Asked<'a> = &'a dyn Fn(&Value, &Rc<DuelState>, Eyes<'_>, &Value) -> Result<Value, Thrown>;

/// `ParityDuelText.atTable`: every ask of the case answered by `answer`, and what its twin answers otherwise. Nothing
/// asked changes the table it is asked of.
pub(crate) fn at_table(input: &Value, answer: Asked<'_>) -> Value {
    let table = start(input);
    let cards = Cards::of(input);
    let secret = field(input, "secret").as_i64().expect("a secret");
    let before = written(&*table);
    let mut out = Vec::new();
    for ask in field(input, "asks").as_array().expect("asks") {
        let eyes = Eyes { seat: int(ask, "seat"), catalog: &cards, secret };
        let lines = field(ask, "lines").as_array().expect("lines");
        let answers: Vec<Value> = lines.iter().map(|line| or(answer(ask, &table, eyes, line))).collect();
        let mut said = Map::new();
        if let Some(header) = ask.get("twin") {
            let other = twin(input, header);
            let differ: Map<String, Value> = lines
                .iter()
                .enumerate()
                .map(|(i, line)| (i, or(answer(ask, &other, eyes, line))))
                .filter(|(i, said)| *said != answers[*i])
                .map(|(i, said)| (i.to_string(), said))
                .collect();
            said.insert("twin".to_string(), Value::Object(differ));
        }
        said.insert("answers".to_string(), Value::Array(answers));
        out.push(Value::Object(said));
    }
    assert_eq!(written(&*table), before, "what was asked changed the table");
    Value::Array(out)
}

/// `ParityDuelText.packed`: each answer once, and which of them stands where.
pub(crate) fn packed(list: Vec<Value>) -> Value {
    let mut of: Vec<Value> = Vec::new();
    let mut is = Vec::new();
    for v in list {
        let at = of.iter().position(|x| *x == v).unwrap_or_else(|| {
            of.push(v);
            of.len() - 1
        });
        is.push(at);
    }
    if of.len() > 1 { json!({ "of": of, "is": is }) } else { json!({ "of": of }) }
}

/// The actions a line of a fixture holds, as texts.
pub(crate) fn actions_in(line: &Value) -> Vec<DuelAction> {
    line.as_array().expect("actions").iter().map(read).collect()
}

/// A line, and where its caret stands.
pub(crate) fn typed(line: &Value) -> (&str, i32) {
    let at = line.get(1).and_then(Value::as_i64).expect("a caret");
    (line.get(0).and_then(Value::as_str).expect("a line"), i32::try_from(at).expect("an Int"))
}

/// The words under `key`.
pub(crate) fn words(input: &Value, key: &str) -> Vec<String> {
    field(input, key).as_array().expect("words").iter().map(|w| w.as_str().expect("a word").to_string()).collect()
}
