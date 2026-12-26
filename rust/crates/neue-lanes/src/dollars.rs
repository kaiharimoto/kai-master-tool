//! `typed-dollars`: a sum of money as a person types it, in the shape `ParityDollars.kt` wrote Kotlin's answers.

use neue_core::ai::usage::dollars::{self, Read};
use neue_core::kotlin;
use serde_json::{Value, json};

/// `typed-dollars`: what each line of a field comes to, and what is said of it.
pub fn typed_dollars(input: &Value) -> Value {
    let texts = |of: &str| -> Vec<String> {
        let all = input[of].as_array().expect("lines");
        all.iter().map(|t| t.as_str().expect("a line").to_string()).collect()
    };
    match input["op"].as_str() {
        Some("constants") => json!([dollars::ROOM, dollars::MOST, dollars::TOO_MUCH, dollars::UNCLEAR]),
        Some("typed") => {
            let cents = input["cents"].as_array().expect("sums");
            cents.iter().map(|c| json!(dollars::typed(c.as_i64().expect("cents")))).collect()
        }
        Some("sum") => {
            let sum = |t: &String| dollars::typed_sum(kotlin::to_double_or_null(t).expect("a number"));
            texts("dollars").iter().map(|t| json!(sum(t))).collect()
        }
        Some("kept") => texts("texts").iter().map(|t| json!(dollars::kept(t))).collect(),
        Some("read") => {
            let answer = |t: &String| {
                let read = match dollars::read(t) {
                    Read::Nothing => json!("nothing"),
                    Read::Unclear => json!("unclear"),
                    Read::Sum(cents) => json!(cents),
                };
                json!([read, dollars::understood(t), dollars::refusal(t)])
            };
            texts("texts").iter().map(answer).collect()
        }
        other => panic!("no op {other:?}"),
    }
}
