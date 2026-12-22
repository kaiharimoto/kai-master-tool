//! R6.4a's lanes, what Ai learns of a deck: how each reads a question and writes its answer, as `ParityLearning.kt`
//! does. A text is folded in the fixtures (forty or more of one character on end are the character and how many), so a
//! runner's input is unfolded before it is asked ([`asked`]) and its answer folded after.

use neue_core::kotlin;
use neue_core::sync::sha256;
use serde_json::{Map, Value, json};

/// A lane's answer: `answer` asked of the input as it was before it was folded, and folded again.
pub fn asked(input: &Value, answer: impl Fn(&Value) -> Value) -> Value {
    each_text(&answer(&each_text(input, &unfolded)), &folded)
}

fn each_text(v: &Value, change: &dyn Fn(&str) -> String) -> Value {
    match v {
        Value::String(s) => Value::String(change(s)),
        Value::Array(a) => Value::Array(a.iter().map(|x| each_text(x, change)).collect()),
        Value::Object(o) => {
            Value::Object(o.iter().map(|(k, x)| (k.clone(), each_text(x, change))).collect::<Map<_, _>>())
        }
        other => other.clone(),
    }
}

/// `folded`: a run of forty or more of one character as `⟦c*n⟧`.
fn folded(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let run = chars[i..].iter().take_while(|c| **c == chars[i]).count();
        if run >= 40 {
            out.push_str(&format!("⟦{}*{run}⟧", chars[i]));
        } else {
            out.extend(&chars[i..i + run]);
        }
        i += run;
    }
    out
}

fn unfolded(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('⟦') {
        let (fold, then) = after.split_once('⟧').expect("a fold ends");
        let (what, times) = fold.rsplit_once('*').expect("a fold says how many");
        out.push_str(before);
        out.push_str(&what.repeat(times.parse().expect("a count")));
        rest = then;
    }
    out + rest
}

/// What `input` holds under `key`.
pub fn field<'a>(input: &'a Value, key: &str) -> &'a Value {
    input.get(key).unwrap_or_else(|| panic!("the input has no {key:?}: {input}"))
}

/// A text.
pub fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    field(input, key).as_str().unwrap_or_else(|| panic!("{key:?} is not text: {input}"))
}

/// A text, or none for a null or a key that is not there.
pub fn maybe<'a>(input: &'a Value, key: &str) -> Option<&'a str> {
    input.get(key).and_then(Value::as_str)
}

/// A Boolean.
pub fn flag(input: &Value, key: &str) -> bool {
    field(input, key).as_bool().unwrap_or_else(|| panic!("{key:?} is no Boolean: {input}"))
}

/// A whole number.
pub fn long_of(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("no whole number: {v}"))
}

/// A Kotlin `Int`.
pub fn int(input: &Value, key: &str) -> i32 {
    int_of(field(input, key))
}

/// A Kotlin `Int`.
pub fn int_of(v: &Value) -> i32 {
    i32::try_from(long_of(v)).expect("an Int")
}

/// A list.
pub fn list<'a>(input: &'a Value, key: &str) -> &'a [Value] {
    items(field(input, key))
}

/// A list.
pub fn items(v: &Value) -> &[Value] {
    v.as_array().unwrap_or_else(|| panic!("no list: {v}"))
}

/// A list of texts.
pub fn texts(input: &Value, key: &str) -> Vec<String> {
    texts_of(field(input, key))
}

/// A list of texts.
pub fn texts_of(v: &Value) -> Vec<String> {
    items(v).iter().map(|x| x.as_str().unwrap_or_else(|| panic!("not text: {x}")).to_string()).collect()
}

/// A list of pairs of texts, as `Pair`s are written.
pub fn pairs(input: &Value, key: &str) -> Vec<(String, String)> {
    list(input, key).iter().map(|p| (texts_of(p)[0].clone(), texts_of(p)[1].clone())).collect()
}

/// An object of texts, in its order.
pub fn text_map(v: &Value) -> Vec<(String, String)> {
    let o = v.as_object().unwrap_or_else(|| panic!("no object: {v}"));
    o.iter().map(|(k, x)| (k.clone(), x.as_str().expect("text").to_string())).collect()
}

/// Kotlin's `length`.
pub fn units(text: &str) -> usize {
    kotlin::length(text)
}

/// `digested(text)`: a text the fixtures do not hold, by its SHA-256 and length.
pub fn digested(text: &str) -> Value {
    json!({ "sha256": sha256::hex_text(text), "units": units(text) })
}

/// A double, as its bits were written.
pub fn double_of(v: &Value) -> f64 {
    let bits = text(v, "bits");
    f64::from_bits(u64::from_str_radix(bits, 16).unwrap_or_else(|_| panic!("no double {bits}")))
}
