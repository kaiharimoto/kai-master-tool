//! `key-scrub`: what a log and a crash leave out, in the shape `ParityKeyScrub.kt` wrote Kotlin's answers.

use neue_core::files::key_scrub;
use serde_json::{Value, json};

/// `key-scrub`: each line of a case as it is kept.
pub fn key_scrub(input: &Value) -> Value {
    match input["op"].as_str() {
        Some("constants") => json!(key_scrub::PLACE),
        Some("scrub") => {
            let texts = input["texts"].as_array().expect("lines");
            texts.iter().map(|t| json!(key_scrub::scrub(t.as_str().expect("a line")))).collect()
        }
        other => panic!("no op {other:?}"),
    }
}
