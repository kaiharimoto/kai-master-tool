//! What an answer of Ai's is drawn as (`AiChat.kt`, `ChatBlocks.kt`, `CardLayouts.kt`), from words alone: a model's words are
//! words, whatever they hold and wherever they are cut.

use neue_pages_common as common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use neue_core::ai::text::chat_markdown::{self, Block};
use neue_core::model::card::CardId;
use neue_core::search::card_index::CardIndex;
use neue_kit::kit::Kit;
use neue_kit::layout::{Constraints, Placed, measure};
use neue_pages::ai::answer::{CARD, Sheet};
use neue_pages::ai::cards::Names;
use neue_pages::shell::App;

/// An answer with one of everything in it.
const WHOLE: &str = "## What it does\n\nOpen **Made-up Lantern** or `three` *hands* of [[Made-up Lantern]].\n\n- One of [[Made-up Kettle]]\n- \
Two\n\n7. Seven\n8. Eight\n\n> Quoted\n\n---\n\n| Card | Copies |\n|---|---|\n| [[Made-up Lantern]] | 3 |\n| Nobody's | 12% |\n\n\
```rust\nlet a = 1;\n```\n\n```chart\n{\"type\":\"bar\",\"title\":\"Wins\",\"labels\":[\"A\",\"B\"],\"series\":[{\"name\":\"One\",\
\"values\":[1,2]},{\"name\":\"Two\",\"values\":[3,1]}]}\n```\n\n```cards\n## Starters\n3 Made-up Lantern\n1 Nobody at all here\n```\n\n\
```deck\nMain:\n3 Made-up Lantern\nExtra:\n1 Made-up Kettle\n```\n\n```compare\nout: 2 Made-up Lantern\nin: 1 Made-up Kettle\n```\n\n\
```line\n[[Made-up Lantern]] → Normal Summon it\nThen draw\n```\n\n```board\nmonsters: Made-up Lantern, -, Made-up Kettle\nspells: Made-up \
Lantern (set)\nhand: 2 Made-up Kettle\n```\n";

struct Desk {
    app: App,
    kit: Kit,
    names: Names,
}

impl Desk {
    fn new() -> Self {
        Desk { app: common::scene(), kit: common::kit(), names: Names::default() }
    }

    fn drawn_as(&self, blocks: &[Block], width: i32) -> Placed {
        let app = &self.app;
        let sheet = Sheet {
            kit: &self.kit,
            pool: &app.builder.cards,
            names: &self.names,
            faces: &app.faces,
            corner: &|_| None,
            phone: false,
            pictured: false,
        };
        measure(
            &sheet.blocks(blocks, width),
            Constraints { min_height: 0, max_height: 1 << 24, ..Constraints::fixed(width, 0) },
        )
    }

    fn drawn(&self, text: &str, width: i32) -> Placed {
        self.drawn_as(&chat_markdown::parse(text, false), width)
    }
}

fn says(placed: &Placed) -> Vec<String> {
    placed.readings().into_iter().map(|r| r.value).collect()
}

fn presses(placed: &Placed) -> Vec<String> {
    placed.presses().into_iter().map(|(press, _)| press.name.clone()).collect()
}

/// Whether the pool knows the card a press opens.
fn known(desk: &Desk, press: &str) -> bool {
    let id = press.strip_prefix(CARD).and_then(|id| id.parse().ok()).map(CardId);
    id.is_some_and(|id| desk.app.builder.cards.by_id(id).is_some())
}

/// What is wrong with `text` drawn: past its width, or something to press that is not a card of the pool.
fn wrong(desk: &Desk, text: &str, streaming: bool, width: i32) -> Option<String> {
    let placed = desk.drawn_as(&chat_markdown::parse(text, streaming), width);
    let press = presses(&placed).into_iter().find(|press| !known(desk, press));
    let reads = placed.readings().into_iter().find(|r| r.exact[0] < 0.0 || r.exact[2] > width as f32 + 0.5);
    press.map(|p| format!("{p} in {text:?}")).or(reads.map(|r| format!("{} at {:?} in {text:?}", r.value, r.exact)))
}

#[test]
fn an_answer_cut_at_any_letter_is_words_and_cards_within_its_width() {
    let desk = Desk::new();
    for (at, _) in WHOLE.char_indices() {
        for streaming in [true, false] {
            assert_eq!(wrong(&desk, &WHOLE[..at], streaming, 380), None);
        }
    }
}

#[test]
fn whatever_is_written_is_words_and_cards_within_its_width() {
    let file = common::folder().join("../../parity/ai-text.json");
    let kept: serde_json::Value = serde_json::from_slice(&std::fs::read(file).expect("the lane")).expect("json");
    let mut texts = BTreeSet::new();
    strings(&kept["cases"], &mut texts);
    assert!(texts.len() > 200, "{}", texts.len());
    let shaken = stirred(&texts.iter().copied().chain(WHOLE.split("\n\n")).collect::<Vec<_>>(), 4_000);
    let texts: Vec<&str> = texts.into_iter().chain(shaken.iter().map(String::as_str)).collect();
    let desk = Desk::new();
    let found: Vec<String> = texts.iter().filter_map(|text| wrong(&desk, text, false, 380)).collect();
    assert!(found.is_empty(), "{} of {}: {}", found.len(), texts.len(), found[..found.len().min(5)].join("\n"));
}

/// `seeds` cut at any letter and put together again with marks between them, `many` times, the same every run.
fn stirred(seeds: &[&str], many: usize) -> Vec<String> {
    const MARKS: [&str; 26] = [
        "**",
        "*",
        "_",
        "`",
        "```",
        "[[",
        "]]",
        "|",
        "\n",
        "\n\n",
        "\n- ",
        "\n1. ",
        "\n## ",
        "\n> ",
        "\n---\n",
        "|---|:-:|\n",
        "```cards\n",
        "```deck\n",
        "```board\nfield: ",
        "```line\n",
        "```compare\n",
        "```chart\n{",
        "<b>",
        "https://example.org/a?b=[c](d)",
        "\u{1f0cf}\u{301}",
        "\u{202e}",
    ];
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut below = |most: usize| {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(state >> 33).expect("a word") % most
    };
    let mut one = || {
        let mut text = String::new();
        for _ in 0..2 + below(6) {
            let letters: Vec<char> = seeds[below(seeds.len())].chars().collect();
            let from = below(letters.len() + 1);
            let most = below(160);
            text.extend(letters[from..].iter().take(most));
            text.push_str(MARKS[below(MARKS.len())]);
        }
        text
    };
    (0..many).map(|_| one()).collect()
}

/// Every string longer than a word or two in `value`'s inputs.
fn strings<'v>(value: &'v serde_json::Value, out: &mut BTreeSet<&'v str>) {
    match value {
        serde_json::Value::String(text) if text.len() > 12 => {
            out.insert(text);
        }
        serde_json::Value::Array(values) => values.iter().for_each(|v| strings(v, out)),
        serde_json::Value::Object(of) => of.values().for_each(|v| strings(v, out)),
        _ => {}
    }
}

#[test]
fn an_answer_says_all_it_was_given_and_nothing_else() {
    let placed = Desk::new().drawn(WHOLE, 420);
    let said = says(&placed);
    let words = [
        "What it does",
        "Open Made-up Lantern or three hands of Made-up Lantern.",
        "\u{2013}",
        "One of Made-up Kettle",
        "\u{2013}",
        "Two",
        "07",
        "Seven",
        "08",
        "Eight",
        "Quoted",
        "Card",
        "Copies",
        "Made-up Lantern",
        "3",
        "Nobody's",
        "12%",
        "let a = 1;",
        "Wins",
    ];
    let first: Vec<&str> = said.iter().map(String::as_str).take(words.len()).collect();
    assert_eq!(first, words);
    let rest = &said[words.len()..];
    let count = |of: &str| rest.iter().filter(|w| *w == of).count();
    // A chart's two series, the list's label and its count, a card nobody knows as its name, and the sections of a deck.
    for one in ["One", "Two", "Starters", "4", "Nobody at all here", "Decklist", "3 \u{b7} 1", "Main", "Extra"] {
        assert_eq!(count(one), 1, "{one}: {rest:?}");
    }
    for one in
        ["out  \u{2212}2", "in  +1", "The deck shrinks by 1.", "01", "Normal Summon it", "02", "Then draw", "Set"]
    {
        assert_eq!(count(one), 1, "{one}: {rest:?}");
    }
    assert_eq!(count("Hand"), 1);
}

/// Where the words `of` stand, and how far right they reach.
fn at(placed: &Placed, of: &str) -> [f32; 4] {
    placed.readings().into_iter().find(|r| r.value == of).unwrap_or_else(|| panic!("no {of}")).exact
}

#[test]
fn a_card_named_opens_from_every_line_it_is_on_and_a_name_nobody_has_opens_nothing() {
    let desk = Desk::new();
    let text = "Begin with [[Made-up Lantern]], never [[No such card as this]], and see https://example.org/x(y).";
    let placed = desk.drawn(text, 1_000);
    assert_eq!(presses(&placed), ["ai:card:900000001"]);
    let (press, one) = placed.presses().into_iter().next().map(|(p, at)| (p.clone(), at)).expect("a link");
    assert_eq!((press.caption.as_deref(), press.off), (Some("Open"), false));
    let words = desk.kit.width_of("Begin with ", neue_kit::kit::Role::Text) as f32;
    assert!((one[0] - words).abs() < 2.0 && one[2] - one[0] > 90.0, "{one:?}");
    // Cut in two by a line's end, it is pressed on both.
    let narrow = desk.drawn(text, 130);
    let links = narrow.presses();
    assert_eq!(links.len(), 2, "{links:?}");
    assert!(links[1].1[1] >= links[0].1[3] - 1.0 && links[1].1[0] < 1.0);
    // Its passcode names it, and so does a name a letter out.
    for name in ["900000001", " made-up lantern ", "Made-up Lantrn"] {
        assert_eq!(presses(&desk.drawn(&format!("[[{name}]]"), 400)), ["ai:card:900000001"], "{name}");
    }
}

#[test]
fn a_card_named_is_looked_for_again_in_another_pool() {
    let mut desk = Desk::new();
    let cards = desk.app.builder.cards.cards().to_vec();
    let text = "[[Made-up Zephyr]]";
    assert_eq!(presses(&desk.drawn(text, 400)).len(), 1);
    desk.app.builder.renew_pool(CardIndex::build(cards[..1].to_vec()));
    assert_eq!(presses(&desk.drawn(text, 400)).len(), 0);
    desk.app.builder.renew_pool(CardIndex::build(cards));
    assert_eq!(presses(&desk.drawn(text, 400)).len(), 1);
}

#[test]
fn a_table_fits_wraps_or_stands_a_row_at_a_time_and_is_never_past_its_room() {
    let desk = Desk::new();
    let text = "| Card | What for | Copies |\n|---|:--:|---|\n| Lantern | It begins nearly every line there is | 3 |\n| Kettle \
                | Little | 12% |";
    let wide = desk.drawn(text, 600);
    let (head, cell, few) = (at(&wide, "What for"), at(&wide, "It begins nearly every line there is"), at(&wide, "3"));
    assert!(
        (f32::midpoint(head[0], head[2]) - f32::midpoint(cell[0], cell[2])).abs() < 1.5,
        "in the middle of its column"
    );
    assert!(cell[3] - cell[1] < 30.0, "on one line");
    // Figures end where each other do.
    assert!(at(&wide, "12%")[0] <= few[0]);
    let wrapped = desk.drawn(text, 260);
    let cell = at(&wrapped, "It begins nearly every line there is");
    assert!(cell[3] - cell[1] > 30.0, "on more than one: {cell:?}");
    assert!((at(&wrapped, "Card")[1] - at(&wrapped, "What for")[1]).abs() < 1.0, "still side by side");
    // Too narrow for its longest words, a row at a time: the headers beside each one's cells, the first cell its title.
    let stacked = desk.drawn(text, 120);
    let said = says(&stacked);
    let whole = "It begins nearly every line there is";
    let rows = ["Lantern", "What for", whole, "Copies", "3", "Kettle", "What for", "Little", "Copies", "12%"];
    assert_eq!(said, rows);
}

#[test]
fn what_is_still_being_written_says_so_and_a_chart_that_cannot_be_read_is_its_own_words() {
    let desk = Desk::new();
    let cut = |text: &str| says(&desk.drawn_as(&chat_markdown::parse(text, true), 400));
    assert!(cut("```chart\n{\"type\":").iter().all(|w| !w.contains('{')), "{:?}", cut("```chart\n{\"type\":"));
    assert_eq!(cut("```chart\n{\"type\":").len(), 1);
    let broken = says(&desk.drawn("```chart\nnot a chart\n```", 400));
    assert!(broken.iter().any(|w| w.contains("not a chart")), "{broken:?}");
}

#[test]
fn a_card_going_out_is_fainter_and_an_empty_zone_stands_where_a_card_would() {
    let desk = Desk::new();
    let board = "```board\nemz: Made-up Kettle\nmonsters: -, Made-up Lantern\nfield: Made-up Pergola\n```";
    let placed = desk.drawn(board, 400);
    let (left, monster, field) =
        (at(&placed, "Made-up Kettle"), at(&placed, "Made-up Lantern"), at(&placed, "Made-up Pergola"));
    assert!((left[0] - monster[0]).abs() < 1.0, "the Extra Monster Zone is over the second column");
    assert!(left[3] <= monster[1] && monster[3] <= field[1] && field[0] < monster[0]);
    assert_eq!(presses(&placed).len(), 3);
}

/// The words read in the panel of the picture whose words `file` keeps, from the first of an answer's blocks to the last, and where
/// each stands from the answer's own corner, in tenths of a pixel.
fn studios(file: &Path, (left, top): (i64, i64), last: &str) -> Vec<(String, [i64; 4])> {
    let mut out = Vec::new();
    for (property, words, at) in common::semantics_in_order(file) {
        if property != "Text" || at[0] < left * 1_000 || at[1] < top * 1_000 || at[3] <= at[1] {
            continue;
        }
        let from = [left, top, left, top];
        let done = words == last;
        out.push((words, [0, 1, 2, 3].map(|i| (at[i] - from[i] * 1_000 + 50).div_euclid(100))));
        if done {
            return out;
        }
    }
    panic!("{}: nothing says {last:?}", file.display());
}

/// The same as the studio said it, kept apart from the picture: one written anew says whole pixels, and an answer is held to a tenth.
fn studios_own(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/answers/{name}.jsonl"))
}

fn words_of(name: &str) -> PathBuf {
    common::folder().join(format!("../ai/{name}.semantics.jsonl"))
}

/// B1432: a picture of Ai's the Rust app writes anew is read as Kotlin's is.
#[test]
fn a_picture_written_anew_is_read_as_the_studio_s_is() {
    let dir = tempfile::tempdir().expect("a folder");
    let (kept, anew) = (words_of("words"), dir.path().join("words.semantics.jsonl"));
    std::fs::write(&anew, common::answers::said(&common::semantics_in_order(&kept))).expect("written");
    let read = |file: &Path| studios(file, CORNER, LAST);
    assert_eq!(read(&anew), read(&kept));
}

/// Where the panel's answers begin in a window of the studio's size, and the last words of the first of them.
const CORNER: (i64, i64) = (1_448, 212);
const LAST: &str = "The last words stand after the code.";

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "measured against a picture drawn on Linux, whose letters another system draws otherwise"
)]
fn every_word_stands_where_the_studio_has_it() {
    let width = 432;
    let desk = Desk::new();
    for (name, last) in [("words", LAST), ("tables", "The last is too wide, so it reads a row at a time.")] {
        let talk = std::fs::read_to_string(common::folder().join(format!("../ai/{name}.talk.json"))).expect("the talk");
        let talk: serde_json::Value = serde_json::from_str(&talk).expect("json");
        let text = talk["session"]["turns"][1]["parts"][0]["text"].as_str().expect("an answer");
        let ours: Vec<(String, [i64; 4])> = desk
            .drawn(text, width)
            .readings()
            .into_iter()
            .filter(|r| r.property == neue_kit::layout::Property::Text)
            .map(|r| (r.value, r.exact.map(|v| (f64::from(v) * 10.0).round() as i64)))
            .collect();
        assert_eq!(ours, studios(&studios_own(name), CORNER, last), "{name}");
    }
}
