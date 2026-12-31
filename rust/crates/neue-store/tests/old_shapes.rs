//! Every shape an older build stored, one by one (`docs/rust/R2.md`, "What `OldDataTest` holds"): each document of
//! `fixtures/old/documents.json` is read here by the reader Rust has for it, and what was read is the same once it is written
//! and read again. What a shape's older values mean is held by the lanes of its format.
//!
//! **When a shape changes, its old one is added there**, a line: what it is a test of, what reads it, and its text. What reads it is
//! a line of `old_data`'s.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

mod old_data;

use std::collections::BTreeSet;

use neue_core::json;
use neue_store::files::{self, Reading};
use old_data::Shape;

/// The text of `shape` as its reader takes it, and whether there is anything in it to read: a log's lines that are none are passed
/// over, where any of it is a line.
fn as_read(shape: &Shape) -> (String, bool) {
    if !shape.path.ends_with("jsonl") {
        return (shape.text.clone(), json::parse(&shape.text).is_ok());
    }
    let lines: Vec<&str> = shape.text.lines().filter(|line| json::parse(line).is_ok()).collect();
    (lines.join("\n"), !lines.is_empty())
}

#[test]
fn every_test_of_old_data_has_its_documents_read() {
    let shapes = old_data::shapes();
    let mut read = BTreeSet::new();
    let mut wrong = Vec::new();
    for shape in &shapes {
        let (text, holds) = as_read(shape);
        let reads = match shape.part {
            Some(reads) => reads(&shape.text),
            None => !matches!(files::read(&shape.path, &text), Reading::Unread | Reading::Unknown),
        };
        if reads && !shape.refused {
            read.insert(shape.test.as_str());
        }
        if reads == (shape.refused || !holds) {
            wrong.push(format!("{} ({}) reads: {reads}\n{}", shape.test, shape.path, shape.text));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
    let all: BTreeSet<&str> = shapes.iter().map(|shape| shape.test.as_str()).collect();
    let unread: Vec<&&str> = all.difference(&read).collect();
    assert!(unread.is_empty(), "of these nothing reads: give each its codec's line in old_data/mod.rs\n{unread:?}");
    println!("{} tests, {} documents", all.len(), shapes.len());
}

/// While Kotlin's `OldDataTest` is there, every test of it has its documents in the file, each read by what the test reads it by.
/// That their words are the same is held where they are said: `OldDataFixtureTest`.
#[test]
fn the_documents_are_kotlins() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../app/core/src/commonTest/kotlin/com/kaiharimoto/mastertool/core/compat/OldDataTest.kt"
    );
    let Ok(source) = std::fs::read_to_string(path) else { return };
    let source = source.replace("\r\n", "\n");
    let mut theirs = BTreeSet::new();
    let mut tests = 0;
    for after in source.split("\n    @Test\n").skip(1) {
        let body = after.trim_ascii_start().strip_prefix("fun ").expect("a test's function");
        let test = &body[..body.find('(').expect("its name")];
        let body = &body[..body.find("\n    }").unwrap_or(body.len())];
        for (call, refused) in [("stored(\"", false), ("storedAsNothing(\"", true)] {
            let calls = body.split(call).skip(1).map(|said| said.split_once('"').expect("what reads it").0);
            theirs.extend(calls.map(|reads| (test.to_string(), reads.to_string(), refused)));
        }
        assert!(theirs.iter().any(|(of, ..)| of == test), "{test} keeps none of its documents: hand each to `stored`");
        tests += 1;
    }
    assert_eq!(tests, source.matches("@Test").count(), "each test is found");
    let ours: BTreeSet<_> = old_data::shapes().into_iter().map(|s| (s.test, s.reads, s.refused)).collect();
    let differ: Vec<_> = theirs.symmetric_difference(&ours).collect();
    assert!(differ.is_empty(), "written again by OldDataFixtureTest: {differ:?}");
}
