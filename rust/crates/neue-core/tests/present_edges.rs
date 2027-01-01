//! What no kept answer held of Present's own logic: styled words as they are edited, the steps of Undo, a take's sound, clock, lines and
//! chapters, and what a computer's cameras are called. Each was a small mistake planted in the code that every lane let through
//! (`tools/mistakes`, 1 January 2027). Everything is made up.

use neue_core::duel::rules::DuelRandom;
use neue_core::kotlin;
use neue_core::present::edit::edit_history::EditHistory;
use neue_core::present::edit::rich_text;
use neue_core::present::edit::{editor_edits, present_edits};
use neue_core::present::play::present_show::Cursor;
use neue_core::present::present_model::{DeckFocus, DeckSnapshot, Element, Para, Presentation, Run, RunStyle, Slide};
use neue_core::present::record::chapters::{self, MIN_MS};
use neue_core::present::record::take::TakeEvent;
use neue_core::present::record::take_clock::TakeClock;
use neue_core::present::record::take_log::{PresenterView, TakeLog};
use neue_core::present::record::{camera_names, take_paths, wav};
use neue_core::present::{slide_layouts, themes};

fn run(text: &str, weight: Option<i32>) -> Run {
    Run { text: text.into(), style: RunStyle { weight, ..RunStyle::new() } }
}

fn para(runs: &[(&str, Option<i32>)]) -> Para {
    Para { runs: runs.iter().map(|(text, weight)| run(text, *weight)).collect(), ..Para::new() }
}

/// Each paragraph's runs, with how heavy each is.
fn read(paras: &[Para]) -> Vec<Vec<(&str, Option<i32>)>> {
    paras.iter().map(|p| p.runs.iter().map(|r| (r.text.as_str(), r.style.weight)).collect()).collect()
}

const BOLD: Option<i32> = Some(700);

/// Words typed or taken out at either end of a bold stretch, and in its middle, leave the rest as it was.
#[test]
fn a_style_keeps_to_its_words() {
    let old = [para(&[("one ", None), ("two", BOLD), (" three", None)])];
    let edited = |new: &str| rich_text::edit(&old, new);
    assert_eq!(read(&edited("one tw-o three")), [[("one ", None), ("tw-o", BOLD), (" three", None)]]);
    assert_eq!(read(&edited("one two! three")), [[("one ", None), ("two!", BOLD), (" three", None)]]);
    assert_eq!(read(&edited("one  three")), [[("one  three", None)]]);
    assert_eq!(read(&edited("two three")), [vec![("two", BOLD), (" three", None)]]);
    assert_eq!(read(&edited("one two")), [vec![("one ", None), ("two", BOLD)]]);
    assert_eq!(read(&edited("")), [[("", None)]]);
    let bold = |paras: &[Para], from, to| rich_text::restyle(paras, from, to, |s| RunStyle { weight: BOLD, ..s });
    let plain = [para(&[("one two three", None)])];
    assert_eq!(read(&bold(&plain, 4, 7)), read(&old));
    assert_eq!(read(&bold(&plain, 0, 3)), [vec![("one", BOLD), (" two three", None)]]);
    assert_eq!(read(&bold(&plain, 8, 13)), [vec![("one two ", None), ("three", BOLD)]]);
    assert_eq!(read(&bold(&old, 0, 4)), [vec![("one two", BOLD), (" three", None)]]);
    // What is picked is styled as its first letter is, and past the end as the last.
    let weight = |from, to| rich_text::style_of(&old, from, to).weight;
    assert_eq!((weight(3, 5), weight(4, 4), weight(6, 9), weight(7, 7)), (None, BOLD, BOLD, None));
    let ends = [para(&[("one ", None), ("two", BOLD)])];
    assert_eq!(rich_text::style_of(&ends, 9, 9).weight, BOLD);
}

/// Two hundred steps are kept, and with them gone there is nothing to do again either.
#[test]
fn two_hundred_steps_of_undo_are_kept() {
    let mut history = EditHistory::default();
    for i in 0..205 {
        history.push(i, "Edit", None);
    }
    let back: Vec<i32> = std::iter::from_fn(|| history.undo(0)).collect();
    assert_eq!((back.len(), back.first(), back.last()), (200, Some(&204), Some(&5)));
    assert!(history.can_redo() && !history.can_undo());
    history.clear();
    assert!(!history.can_redo());
}

/// The bytes of a sound file with something between what it says of itself and the sound.
fn sound(between: &[u8]) -> Vec<u8> {
    let whole = wav::header(8_000, 1, 1_600);
    [&whole[..36], between, &whole[36..]].concat()
}

/// A file that is cut short, or another's, is no sound, and brings nobody down; what other programs write between is passed over.
#[test]
fn a_sound_file_is_read_however_it_ends() {
    let head = sound(&[]);
    for length in 0..head.len() {
        assert_eq!(wav::read(&head[..length], 2_000), None, "{length}");
    }
    let read = |head: &[u8], length: i64| wav::read(head, length).map(|info| (info.data_start, info.data_bytes));
    assert_eq!(read(&head, 44 + 1_600), Some((44, 1_600)));
    assert_eq!(read(&head, 44 + 1_599), Some((44, 1_598)), "cut as it was written: whole samples to the file's end");
    assert_eq!(read(&head, 9_000), Some((44, 1_600)), "what follows the sound is none of it");
    assert_eq!(read(&sound(b"LIST\x04\0\0\0abcd"), 9_000), Some((56, 1_600)));
    assert_eq!(read(&sound(b"LIST\x03\0\0\0abc\0"), 9_000), Some((56, 1_600)), "an odd one is filled up by a byte");
    for (at, word) in [(0, b"RIFX"), (8, b"AVI ")] {
        let mut other = head.clone();
        other[at..at + 4].copy_from_slice(word);
        assert_eq!(wav::read(&other, 9_000), None, "{}", String::from_utf8_lossy(word));
    }
    // One that says what it is at the very end of what was read.
    let ends = [&head[..12], b"LIST\x08\0\0\0abcdefgh", &head[12..36], b"data"].concat();
    assert_eq!(wav::read(&ends, 9_000), None);
}

/// Paused twice is paused once, and carried on without a pause is nothing. A machine's clock may begin at nought.
#[test]
fn a_takes_clock_stands_still_while_it_is_paused() {
    let mut clock = TakeClock::default();
    clock.pause(5);
    clock.resume(9);
    assert_eq!(clock.elapsed(50), 0);
    clock.start(0);
    clock.start(40);
    assert_eq!(clock.elapsed(50), 50);
    clock.resume(50);
    assert_eq!(clock.elapsed(60), 60);
    clock.pause(60);
    clock.pause(80);
    assert!(clock.paused() && !clock.running());
    assert_eq!(clock.elapsed(99), 60);
    clock.resume(100);
    clock.resume(120);
    assert_eq!(clock.elapsed(130), 90);
    let mut at_nought = TakeClock::default();
    at_nought.start(0);
    at_nought.pause(0);
    assert!(at_nought.paused() && at_nought.elapsed(10) == 0);
}

/// What the pen drew is written down as it grows, and begun again where it is another line.
#[test]
fn a_pens_line_is_written_as_it_grows() {
    let drawn = |steps: &[&[&[(f32, f32)]]]| {
        let mut log = TakeLog::default();
        for (i, ink) in steps.iter().enumerate() {
            let ink = ink.iter().map(|stroke| stroke.to_vec()).collect();
            log.observe(
                i64::try_from(i).expect("few"),
                PresenterView { cursor: Cursor::new(0, 0), overview: false, blank: None, laser: None, ink },
            );
        }
        log.events().iter().skip(1).map(|e| (e.kind.clone(), e.x, e.y)).collect::<Vec<_>>()
    };
    let start = |x, y| (TakeEvent::INK_START.to_string(), x, y);
    let ink = |x, y| (TakeEvent::INK.to_string(), x, y);
    let clear = (TakeEvent::INK_CLEAR.to_string(), 0.0, 0.0);
    let (a, b, c) = ((1.0, 1.0), (1.0, 2.0), (2.0, 1.0));
    assert_eq!(
        drawn(&[&[&[a]], &[&[a]], &[&[a, b]], &[&[a, b], &[c]]]),
        [start(1.0, 1.0), ink(1.0, 2.0), start(2.0, 1.0)]
    );
    assert_eq!(
        drawn(&[&[&[a, a]], &[&[a, b]]])[2..],
        [clear.clone(), start(1.0, 1.0), ink(1.0, 2.0)],
        "another in one height alone"
    );
    assert_eq!(drawn(&[&[&[a, a]], &[&[a, c]]])[2..], [clear.clone(), start(1.0, 1.0), ink(2.0, 1.0)]);
    assert_eq!(drawn(&[&[&[a], &[b]], &[&[c]]])[2..], [clear.clone(), start(2.0, 1.0)], "fewer of them");
    let two = drawn(&[&[&[a], &[b]], &[&[c], &[b]]]);
    assert_eq!(two[2..], [clear.clone(), start(2.0, 1.0), start(1.0, 2.0)], "the first of two is another");
    assert_eq!(drawn(&[&[&[a], &[b]], &[&[a]]])[2..], [clear, start(1.0, 1.0)], "the last taken back");
}

fn mark(at: i64, text: &str) -> TakeEvent {
    TakeEvent { text: text.into(), ..TakeEvent::new(at, TakeEvent::MARK) }
}

/// Every chapter runs ten seconds at least, the last one too, and one of ten seconds is one.
#[test]
fn a_chapter_runs_ten_seconds() {
    let p = Presentation::new("p", "Made-up");
    let of = |marks: &[(i64, &str)], length| {
        let marks: Vec<TakeEvent> = marks.iter().map(|(at, text)| mark(*at, text)).collect();
        chapters::of(&p, &marks, length).into_iter().map(|c| (c.at_ms, c.title)).collect::<Vec<_>>()
    };
    let four = [(0, "A"), (MIN_MS, "B"), (2 * MIN_MS, "C"), (3 * MIN_MS, "D")];
    let titles = |length| of(&four, length).into_iter().map(|(_, title)| title).collect::<String>();
    assert_eq!((titles(4 * MIN_MS), titles(4 * MIN_MS - 1)), ("ABCD".into(), "ABC".into()));
    assert_eq!(titles(3 * MIN_MS - 1), "", "two are no chapters");
    let named = |first: i64| of(&[(first, "A"), (20_000, "B"), (40_000, "C")], 90_000)[0].clone();
    assert_eq!((named(0), named(1)), ((0, "A".into()), (0, "A".into())));
    assert_eq!(named(MIN_MS), (0, "Intro".into()));
    // A mark with no words is none, and two alike in a row are one.
    assert_eq!(of(&[(0, "A"), (20_000, " "), (30_000, "B"), (50_000, "B"), (70_000, "C")], 90_000).len(), 3);
    let an_hour = |at| chapters::text(&[chapters::Chapter { at_ms: at, title: "A".into() }]);
    assert_eq!((an_hour(3_599_999), an_hour(3_600_000)), ("59:59 A".into(), "1:00:00 A".into()));
}

/// A computer's cameras by what `FFmpeg` prints, in both of its ways, and a Mac's without its screens.
#[test]
fn a_camera_is_found_in_what_is_printed() {
    let names = |log: &str, audio| camera_names::dshow(log, audio).into_iter().map(|d| d.name).collect::<Vec<_>>();
    let now = "[dshow @ 000001f0]  \"Made-up Camera\" (video)\n[dshow @ 000001f0]   Alternative name \"@device_pnp\"\n\
               [dshow @ 000001f0] \"Both\" (video,audio)\n[dshow @ 000001f0] \"Made-up [2] Ear\"(audio)\n\
               [dshow @ 000001f0] \"Turned\" (audio,video)\n[dshow @ 000001f0] \"Nothing\" (none)\n\"Plain\" (video)";
    assert_eq!(names(now, false), ["Made-up Camera", "Both", "Turned", "Plain"]);
    assert_eq!(names(now, true), ["Both", "Made-up [2] Ear", "Turned"]);
    let before = "[dshow @ 01] DirectShow video devices (some may be both)\n[dshow @ 01]  \"Made-up Camera\"\n\
                  [dshow @ 01]     Alternative name \"@device_pnp\"\n[dshow @ 01] DirectShow audio devices\n[dshow @ 01]  \"Ear\"\n\
                  [dshow @ 01] said \"no device\" here";
    assert_eq!((names(before, false), names(before, true)), (vec!["Made-up Camera".into()], vec!["Ear".into()]));
    let mac = "[AVFoundation indev @ 0x7f] AVFoundation video devices:\n[AVFoundation indev @ 0x7f] [0] FaceTime Made-up\n\
               [AVFoundation indev @ 0x7f] [1]  Another [2] one\n[AVFoundation indev @ 0x7f] [2] Capture screen 0\n\
               [AVFoundation indev @ 0x7f] AVFoundation audio devices:\n[AVFoundation indev @ 0x7f] [0] Ear";
    let found: Vec<(String, String)> = camera_names::avfoundation(mac).into_iter().map(|d| (d.name, d.input)).collect();
    let kept = |name: &str, input: &str| (name.to_string(), input.to_string());
    assert_eq!(found, [kept("FaceTime Made-up", "0:none"), kept("Another [2] one", "1:none")]);
}

/// The next take is one past the last that is called as a take is.
#[test]
fn a_take_is_numbered_by_takes() {
    let next = |names: &[&str]| take_paths::next_name(&names.iter().map(ToString::to_string).collect::<Vec<_>>());
    assert_eq!((next(&[]), next(&["Take 2", " Take 7 "])), ("Take 1".into(), "Take 8".into()));
    assert_eq!(next(&["Retake 9", "My Take 9", "Take ", "Take 3b", "Take 1"]), "Take 2");
}

/// A theme by any of its names, and by what the page calls it.
#[test]
fn a_theme_is_found_by_what_it_is_called() {
    for name in ["master", "Master UI", "master_ui", "masterui", "master light", "Master UI light"] {
        assert_eq!(themes::named(name).map(|t| t.id), Some(themes::MASTER.to_string()), "{name}");
    }
    for name in ["master dark", "Master UI Dark", "masterui-dark"] {
        assert_eq!(themes::named(name).map(|t| t.id), Some(themes::MASTER_DARK.to_string()), "{name}");
    }
    for theme in themes::all() {
        assert_eq!(themes::named(&theme.name).map(|t| t.id), Some(theme.id.clone()), "{}", theme.name);
        assert_eq!(themes::named(&theme.id).map(|t| t.id), Some(theme.id.clone()));
    }
    assert!(themes::named("").is_none());
}

/// A name of two letters is changed where it stands as a word; one letter is too little to go by.
#[test]
fn a_creators_name_is_changed_where_it_stands() {
    let titled = |creator: &str, text: &str| {
        let slide = Slide {
            layout: slide_layouts::TITLE.into(),
            elements: vec![Element { paras: vec![para(&[(text, None)])], ..Element::new("e", Element::TEXT) }],
            ..Slide::new("s")
        };
        Presentation { creator: creator.into(), slides: vec![slide], ..Presentation::new("p", "Made-up") }
    };
    let said = |p: &Presentation, name: &str| editor_edits::set_creator(p, name).slides[0].elements[0].plain_text();
    assert_eq!(said(&titled("Jo", "by Jo, not Joan"), "Kim"), "by Kim, not Joan");
    assert_eq!(said(&titled("J", "by J"), "Kim"), "by J");
    assert_eq!(said(&titled("", "Thanks"), "Kim"), "Thanks");
}

/// A slide of the deck holds work of somebody's own where something is written on it, and not where it is spaces.
#[test]
fn spaces_are_no_work() {
    let noted = |notes: &str, note: &str| {
        let deck = DeckFocus { note: note.into(), ..DeckFocus::new() };
        let slide = Slide { notes: notes.into(), deck: Some(deck), ..Slide::new("s") };
        editor_edits::deck_slides_hold_work(&Presentation { slides: vec![slide], ..Presentation::new("p", "Made-up") })
    };
    assert_eq!((noted("", " "), noted(" ", ""), noted("", "x"), noted("x", "")), (false, false, true, true));
    assert_eq!(editor_edits::number(" 1,5 ", 0.0, 9.0).ok().flatten(), Some(1.5));
    assert!(kotlin::is_blank(" "));
}

/// An element made by a module and changed by hand is marked so; one the person made has nothing to mark, and keeps a mark it has.
#[test]
fn what_a_hand_changed_of_a_modules_is_marked() {
    let of = |edited| Element { edited, ..Element::new("e", Element::TEXT) };
    let p = |e: Element| Presentation {
        slides: vec![Slide { elements: vec![e], ..Slide::new("s") }],
        ..Presentation::new("p", "M")
    };
    let marked = |e| present_edits::update_elements(p(e), "s", &["e".to_string()], |e| e).slides[0].elements[0].edited;
    assert_eq!((marked(of(false)), marked(of(true))), (false, true));
}

/// A deck is told by the parts it has: no slide for an Extra Deck it lacks, nor for a rest where every card is in a group or none is.
#[test]
fn a_deck_is_told_by_the_parts_it_has() {
    let told = |deck: DeckSnapshot| {
        let p = Presentation { deck: Some(deck), ..Presentation::new("p", "Made-up") };
        let p = present_edits::steps_from_groups(p, &mut DuelRandom::for_entry(8, 1));
        p.slides.into_iter().map(|slide| slide.title).collect::<Vec<_>>()
    };
    let deck = |main: &[i32], extra: &[i32]| DeckSnapshot {
        main: main.to_vec(),
        extra: extra.to_vec(),
        ..DeckSnapshot::new()
    };
    assert_eq!(told(deck(&[900_000_001], &[])), ["The deck", "Main Deck"]);
    assert_eq!(told(deck(&[900_000_001], &[900_000_002])), ["The deck", "Main Deck", "Extra Deck"]);
}
