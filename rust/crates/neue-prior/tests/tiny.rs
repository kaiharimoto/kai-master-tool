//! The trainer's own network, a sixteenth as wide (`net/tiny.onnx`, made by `net/make.py`), asked what ONNX Runtime was asked:
//! every answer within a thousandth of its. And what is refused, and in what words.

use std::path::{Path, PathBuf};

use neue_core::duel::mapper::train::net_prior::{MAX_MOVES, NetBatch, rank};
use neue_prior::load;
use serde_json::Value;

/// How far from ONNX Runtime an answer may be: the trainer's own bound for it against `PyTorch`.
const WITHIN: f32 = 1e-3;
/// What a move that is only padding is scored.
const MASKED: f32 = -1e9;

fn net() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/net")
}

fn list<T>(case: &Value, key: &str, of: impl Fn(&Value) -> Option<T>) -> Vec<T> {
    case[key].as_array().expect(key).iter().map(|v| of(v).expect(key)).collect()
}

#[allow(clippy::cast_possible_truncation)] // The numbers were single ones before they were written.
fn floats(case: &Value, key: &str) -> Vec<f32> {
    list(case, key, |v| v.as_f64().map(|v| v as f32))
}

fn count(case: &Value, key: &str) -> usize {
    usize::try_from(case[key].as_u64().expect(key)).expect(key)
}

fn batch(case: &Value) -> NetBatch {
    NetBatch {
        size: count(case, "batch"),
        token_count: count(case, "tokens_at"),
        move_count: count(case, "moves_at"),
        tokens: list(case, "tokens", Value::as_i64),
        token_mask: list(case, "token_mask", Value::as_bool),
        step: floats(case, "step"),
        moves: list(case, "moves", Value::as_i64),
        move_mask: list(case, "move_mask", Value::as_bool),
    }
}

#[test]
fn it_answers_as_onnx_runtime_does() {
    let text = std::fs::read_to_string(net().join("tiny.json")).expect("the answers");
    let said: Value = serde_json::from_str(&text).expect("the answers");
    let tiny = load(&net().join("tiny.onnx"), 7).expect("loaded");
    assert_eq!(tiny.version(), 7);
    assert_eq!(tiny.vocab_hash(), said["vocab_hash"].as_str().expect("a hash"));
    assert_eq!(tiny.heads(), list(&said, "heads", |h| h.as_str().map(String::from)));
    assert!(tiny.head_mean().iter().all(|m| *m > 0.0) && tiny.head_mean().len() == tiny.heads().len());
    let cases = said["cases"].as_array().expect("cases");
    assert!(cases.len() >= 5);
    for case in cases {
        let batch = batch(case);
        let out = tiny.run(&batch);
        let shape = (batch.size, batch.token_count, batch.move_count);
        for (ours, theirs) in [(&out.policy, floats(case, "policy")), (&out.value, floats(case, "value"))] {
            assert_eq!(ours.len(), theirs.len(), "{shape:?}");
            let off = ours.iter().zip(&theirs).map(|(a, b)| (a - b).abs()).fold(0.0_f32, f32::max);
            assert!(off <= WITHIN, "{shape:?}: {off} from ONNX Runtime's");
        }
        // So the order it gives a position's moves is the same one, and what is only padding is last.
        for (row, masks) in out.policy.chunks(batch.move_count).zip(batch.move_mask.chunks(batch.move_count)) {
            let real = masks.iter().filter(|m| **m).count();
            assert!(row[real..].iter().all(|score| (score - MASKED).abs() < 1.0));
            assert!(rank(row, real.min(MAX_MOVES)).iter().all(|at| *at < real));
        }
    }
}

#[test]
fn a_position_alone_is_answered_as_it_is_among_others() {
    let text = std::fs::read_to_string(net().join("tiny.json")).expect("the answers");
    let said: Value = serde_json::from_str(&text).expect("the answers");
    let tiny = load(&net().join("tiny.onnx"), 1).expect("loaded");
    let many = batch(&said["cases"][2]);
    let together = tiny.run(&many);
    let (t, m) = (many.token_count, many.move_count);
    for i in 0..many.size {
        let one = NetBatch {
            size: 1,
            tokens: many.tokens[i * t * 5..(i + 1) * t * 5].to_vec(),
            token_mask: many.token_mask[i * t..(i + 1) * t].to_vec(),
            step: vec![many.step[i]],
            moves: many.moves[i * m * 4..(i + 1) * m * 4].to_vec(),
            move_mask: many.move_mask[i * m..(i + 1) * m].to_vec(),
            ..many.clone()
        };
        let alone = tiny.run(&one);
        let near = alone.policy.iter().zip(&together.policy[i * m..]).all(|(a, b)| (a - b).abs() <= WITHIN);
        assert!(near, "position {i}");
    }
}

#[test]
fn what_cannot_be_run_is_refused_in_words() {
    let folder = std::env::temp_dir().join(format!("neue-prior-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let why = |name: &str, bytes: Option<&[u8]>| {
        let file = folder.join(name);
        if let Some(bytes) = bytes {
            std::fs::write(&file, bytes).expect("written");
        }
        load(&file, 3).err().expect("refused")
    };
    assert_eq!(why("net-3.onnx", None), "Network 3's file is missing: net-3.onnx.");
    let whole = std::fs::read(net().join("tiny.onnx")).expect("the network");
    assert_eq!(why("cut.onnx", Some(&whole[..whole.len() / 2])), "Network 3 could not be read: cut.onnx is cut short.");
    assert_eq!(why("empty.onnx", Some(b"")), "Network 3 says nothing of what it was trained on.");
    // A file that says what it was trained on and holds no graph: `vocab_hash` and `heads`, and no more.
    let entry = |key: &str, value: &str| {
        let part = |number: u8, words: &str| {
            [&[number << 3 | 2, u8::try_from(words.len()).expect("short")], words.as_bytes()].concat()
        };
        let held = [part(1, key), part(2, value)].concat();
        [&[14 << 3 | 2, u8::try_from(held.len()).expect("short")], &held[..]].concat()
    };
    let said = [entry("vocab_hash", "0123456789abcdef"), entry("heads", "negates")].concat();
    assert!(why("bare.onnx", Some(&said)).starts_with("Network 3 could not be read: "));
    // One whose graph reads and does not answer for the heads it says it was trained on is refused here, not in a search.
    let other = [&whole[..], &entry("heads", "negates")].concat();
    let said = why("other.onnx", Some(&other));
    assert!(said.starts_with("Network 3 does not run: it answered ") && said.ends_with(" for value, not 1"), "{said}");
    std::fs::remove_dir_all(&folder).expect("gone");
}
