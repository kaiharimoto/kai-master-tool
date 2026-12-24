//! Every shape an older build stored, one by one (`docs/rust/R2.md`, "What `OldDataTest` holds"): each test of Kotlin's
//! `OldDataTest` has its documents read here by the reader Rust has for them, and what was read is the same once it is written
//! and read again. What a shape's older values mean is held by the lanes of its format.
//!
//! **A test Kotlin gains fails this one** until a document of it is read: by its codec's line in `old_data`, and the reader that
//! line names.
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
    let source = old_data::kotlin_test();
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
    let all = old_data::tests(&source);
    assert_eq!(all.len(), source.matches("@Test").count(), "each test is found");
    let unread: Vec<&str> = all.iter().map(|(name, _)| *name).filter(|name| !read.contains(name)).collect();
    assert!(
        unread.is_empty(),
        "shapes of Kotlin's that Rust does not read here: give each its codec's line in old_data/mod.rs\n{}",
        unread.join("\n")
    );
    println!("{} tests, {} documents", all.len(), shapes.len());
}

/// A test whose document nothing here reads is not passed over: the law above would name it.
#[test]
fn a_document_is_found_however_it_is_written() {
    let shapes = old_data::shapes();
    let of = |test: &str| shapes.iter().filter(|s| s.test == test).map(|s| s.text.as_str()).collect::<Vec<_>>();
    // Joined strings, a string with escapes, a value by its name, and a call over several lines.
    assert!(of("aRunTraceAsH8WroteItReads")[0].ends_with("\nnot a run\n"));
    assert_eq!(of("theAskedListAsStep2WritesItReadsAndALaterOnesKeysAreSkipped").last(), Some(&"{"));
    assert_eq!(of("anInboxLineAndALogLineFromBeforeAisMessagesReadAsTheyDid").len(), 2);
}
