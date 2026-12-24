#![allow(clippy::expect_used, clippy::panic)]
mod common;
use common::ai::{called, open};
use neue_pages::{builder::Form, reader};
#[test]
fn over_the_notes_over_the_reader() {
    let (mut w, made) = open((Form::Desk, (1920, 2000), 1.0));
    w.keep("d", "Lamps", &[1, 2], None);
    w.hands.app.builder.deck_id = Some("d".into());
    w.settled();
    reader::page::open(&mut w.hands.app, Some("d"));
    w.settled();
    w.click("reader:tools"); w.settled();
    let row = called(&w, "");
    println!("TOOLS {row:?}");
    let row = row.into_iter().find(|n| n.contains("teaching")).expect("row");
    w.click(&row); w.settled();
    println!("N {:?}", called(&w, "ai:living"));
    let l = called(&w, "ai:living").into_iter().find(|n| n.contains("teach")).expect("teach");
    w.click(&l); w.settled();
    println!("T {:?}", called(&w, "ai:tune:start"));
    w.click("ai:tune:start"); w.settled();
    println!("after {:?} {:?} begun {}", called(&w, "reader:"), w.said(), made.0.borrow().begun.len());
    assert!(called(&w, "reader:").is_empty());
}
