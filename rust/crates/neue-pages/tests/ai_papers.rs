//! The notes and a session's report as documents to keep, beside the ones Kotlin's studio makes of the same made-up deck:
//! what every page draws, line for line. `NEUE_TALK_PDFS=<folder> tools/rust/page_shots.py ai --only notes` makes Kotlin's again,
//! whose pages, inflated, are `fixtures/ui/ai/{notes,report}.pages.txt`. Linux only: the notes stand in Linux's window.
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use common::decks::shots_of;
use neue_core::ai::report::session_report;
use neue_core::ydk::deck_qr::{Miniz, Zlib};
use neue_pages::ai::hands;
use neue_pages::desk::{Button, Input};
use neue_pages::menus::Ask;

#[test]
fn the_documents_are_kotlin_s() {
    let shot = shots_of("ai").into_iter().find(|shot| shot.name == "notes").expect("the shot");
    let mut scene = shot.scene();
    let framed = &mut scene.framed;
    let foot = framed.lay_out().press_at("ai:living:pdf").expect("its foot");
    let (x, y) = (f32::midpoint(foot[0], foot[2]), f32::midpoint(foot[1], foot[3]));
    framed.dispatch(Input::Moved(x, y));
    framed.dispatch(Input::Pressed(x, y, Button::Primary, false));
    framed.dispatch(Input::Released(x, y, Button::Primary));
    let deck = framed.app.builder.deck_id.clone().expect("it is saved");
    let root = framed.app.folder.clone().expect("a folder");
    let text = root.read(&format!("ai/{}", session_report::path(&deck))).expect("its sessions");
    let reports = session_report::read(std::str::from_utf8(&text).ok());
    hands::deliver_report(&mut framed.app, reports.last().expect("one"));
    let made = std::mem::take(&mut framed.app.asked);
    let kept: Vec<_> = made
        .into_iter()
        .filter_map(|ask| if let Ask::KeepDocument { name, bytes, .. } = ask { Some((name, bytes)) } else { None })
        .collect();
    assert_eq!(kept.len(), 2);
    for ((name, bytes), theirs) in kept.iter().zip(["notes", "report"]) {
        let file = common::folder().join(format!("../ai/{theirs}.pages.txt"));
        let theirs = std::fs::read_to_string(file).expect("Kotlin's");
        let ours = pages(bytes).join("\n%% page\n") + "\n";
        for (at, (ours, theirs)) in ours.lines().zip(theirs.lines()).enumerate() {
            assert_eq!(ours, theirs, "{name}: line {at}");
        }
        assert_eq!(ours.lines().count(), theirs.lines().count(), "{name}");
    }
}

/// What each page of a PDF draws, each picture as the plain ground it stands on: the studio had no network to fetch one.
fn pages(pdf: &[u8]) -> Vec<String> {
    let find =
        |from: usize, words: &[u8]| pdf[from..].windows(words.len()).position(|w| w == words).map(|at| from + at);
    let (mut out, mut from) = (Vec::new(), 0);
    while let Some(at) = find(from, b"stream\n") {
        let end = find(at, b"endstream").expect("its end");
        let drawn = Miniz.inflate(&pdf[at + 7..end - 1], 1 << 24).and_then(|text| String::from_utf8(text).ok());
        // A font and a picture are no words, and a font's own table begins otherwise.
        out.extend(drawn.filter(|text| text.starts_with("BT ")).map(|text| grounds(&text)));
        from = end + 9;
    }
    out
}

fn grounds(page: &str) -> String {
    let ground = |line: &str| {
        let parts: Vec<&str> = line.split(' ').collect();
        match parts[..] {
            ["q", wide, "0", "0", tall, x, y, "cm", picture, "Do", "Q"] if picture.starts_with("/Im") => {
                format!("0.95 g {x} {y} {wide} {tall} re f")
            }
            _ => line.to_string(),
        }
    };
    page.lines().map(ground).collect::<Vec<_>>().join("\n")
}
