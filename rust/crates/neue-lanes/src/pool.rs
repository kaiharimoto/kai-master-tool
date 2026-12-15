//! The card pool's lane, `pool-sync`, in the shape `ParityPool.kt` wrote Kotlin's answers. Floats are given as their
//! bits in hexadecimal.

use neue_core::data::pool_sync::{self, PoolProgress, PoolVersion};
use neue_core::stored::generated::PoolRecord;
use serde_json::{Value, json};

fn field<'a>(input: &'a Value, key: &str) -> &'a Value {
    input.get(key).unwrap_or_else(|| panic!("the input has no {key:?}: {input}"))
}

fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    field(input, key).as_str().unwrap_or_else(|| panic!("{key:?} is not text: {input}"))
}

fn long(input: &Value, key: &str) -> i64 {
    field(input, key).as_i64().unwrap_or_else(|| panic!("{key:?} is not a Long: {input}"))
}

fn int(input: &Value, key: &str) -> i32 {
    i32::try_from(long(input, key)).unwrap_or_else(|_| panic!("{key:?} is not an Int: {input}"))
}

fn sign(order: std::cmp::Ordering) -> i32 {
    order as i32
}

/// `PoolSync.kt`'s answers.
pub fn pool_sync(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => json!({
            "key": pool_sync::KEY,
            "bytesPerCard": pool_sync::BYTES_PER_CARD,
            "firstGuess": pool_sync::FIRST_GUESS,
            "maxAgeMs": pool_sync::DEFAULT_MAX_AGE_MS,
        }),
        "compare" => json!({ "sign": sign(pool_sync::compare(text(input, "a"), text(input, "b"))) }),
        "parseUtc" => json!({ "at": pool_sync::parse_utc(text(input, "text")) }),
        "isCurrent" => {
            let remote = PoolVersion {
                database: text(input, "database").to_string(),
                updated: text(input, "updated").to_string(),
            };
            let local = field(input, "local").as_str();
            let synced = field(input, "syncedAt").as_i64();
            json!({ "current": pool_sync::is_current(local, synced, &remote) })
        }
        "progress" => {
            let step = match text(input, "kind") {
                "asking" => PoolProgress::Asking,
                "reading" => PoolProgress::Reading,
                "downloading" => {
                    PoolProgress::Downloading { bytes: long(input, "bytes"), expected: long(input, "expected") }
                }
                "saving" => PoolProgress::Saving { done: int(input, "done"), total: int(input, "total") },
                other => panic!("no step is called {other:?}"),
            };
            json!({ "fraction": format!("{:08x}", step.fraction().to_bits()), "words": step.words() })
        }
        "expected" => {
            let record = field(input, "bytes").as_i64().map(|bytes| PoolRecord {
                version: Some(String::from("made-up")),
                bytes,
                misc: true,
            });
            json!({ "expected": pool_sync::expected(record.as_ref(), int(input, "cards")) })
        }
        "sizes" => {
            let n = long(input, "n");
            json!({ "grouped": pool_sync::grouped(n), "megabytes": pool_sync::megabytes(n), "disk": pool_sync::disk(n) })
        }
        other => panic!("pool-sync has no {other:?}"),
    }
}
