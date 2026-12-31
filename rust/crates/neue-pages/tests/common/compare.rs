//! A page's shot held to the studio's: the whole window and every word of it, within the bounds the frame's are held to.

use std::collections::BTreeSet;

use neue_specimen::page;
use neue_specimen::picture::Picture;

use super::decks::{Part, Scene, Shot, folder_of};
use super::{Read, answers, covering, frame, milli, ours, pixels, semantics_at, semantics_in_order};

/// Whether a word is a time or a day, which the studio's say of the moment they are shot.
fn dated(words: &str) -> bool {
    let day = |part: &str| part.len() == 10 && part.bytes().filter(|b| *b == b'-').count() == 2;
    words == "Just now" || words.contains(" ago") || words.split(' ').any(day)
}

/// How `ours` is drawn against `theirs` within `area`; words where it is past the bound.
pub fn past(theirs: &Picture, ours: &Picture, area: [i32; 4], whole: bool) -> Option<String> {
    let raster = page::compare_within(theirs, ours, area.map(|v| v as u32)).expect("compared");
    let within = if whole { raster.within_bound() } else { raster.element_within_bound() };
    (!within).then(|| format!("{area:?}: {raster:?}"))
}

/// What the studio's picture of `shot` and ours do not share, and where ours is drawn past the bound; nothing while it has not
/// drawn it.
pub fn window(shot: &Shot) -> Vec<String> {
    // A shot the list has and nobody has drawn is drawn here, where answers are written.
    let there = shot.studio(&shot.name).is_some() || answers::writing();
    if there { scene(shot, &shot.scene()) } else { Vec::new() }
}

/// The same of `scene`, the shot's own.
pub fn scene(shot: &Shot, scene: &Scene) -> Vec<String> {
    or_written(shot, scene, judged)
}

/// What `judge` finds wrong, or nothing where the picture is written anew for it. One the Rust app wrote is held to it whole.
fn or_written(shot: &Shot, scene: &Scene, judge: fn(&Shot, &Scene) -> Vec<String>) -> Vec<String> {
    let stem = folder_of(&shot.page).join(&shot.name);
    let wrong = if answers::own(&stem) { own(shot, scene) } else { judge(shot, scene) };
    let differs = !wrong.is_empty() || shot.studio(&shot.name).is_none();
    let written = answers::picture(&stem, differs, || scene.drawn(), &ours(&scene.framed.lay_out()));
    if written { Vec::new() } else { wrong }
}

/// Whether words are another each time a picture is made: a day, a time, how long a run took, or an id made for it.
fn moving(words: &str) -> bool {
    let of = |text: &str, form: &str| {
        let fits = |(b, f): (&u8, u8)| if f == b'0' { b.is_ascii_digit() } else { *b == f };
        text.as_bytes().windows(form.len()).any(|w| w.iter().zip(form.bytes()).all(fits))
    };
    let made = |word: &str| word.len() == 36 && word.split('-').map(str::len).eq([8, 4, 4, 4, 12]);
    let id = words.split(|c: char| !c.is_ascii_hexdigit() && c != '-').any(made);
    dated(words) || of(words, "0:00") || of(words, "0 ms") || id || words.starts_with("world://runs/")
}

/// The same against a picture the Rust app wrote: everything on it, with nothing of what Kotlin's are allowed. Only words that
/// are [`moving`] and have moved are left out, and as many of them have to stand there as did.
fn own(shot: &Shot, scene: &Scene) -> Vec<String> {
    let theirs = shot.studio(&shot.name).expect("a picture");
    let size = scene.framed.size;
    let edge = milli([size.0, size.1, size.0, size.1]);
    let read = |all: Vec<Read>| -> BTreeSet<Read> {
        let within = |(what, words, b): Read| (what, words, [0, 1, 2, 3].map(|i| b[i].clamp(0, edge[i])));
        all.into_iter().map(within).filter(|r| r.2[0] < r.2[2] && r.2[1] < r.2[3]).collect()
    };
    let kept = read(semantics_in_order(&folder_of(&shot.page).join(format!("{}.semantics.jsonl", shot.name))));
    let now = read(ours(&scene.framed.lay_out()));
    let (gone, was): (Vec<&Read>, Vec<&Read>) = kept.difference(&now).partition(|r| !moving(&r.1));
    let (new, is): (Vec<&Read>, Vec<&Read>) = now.difference(&kept).partition(|r| !moving(&r.1));
    let said = |who: &str, r: &Read| format!("{}: {who} {} {:?} at {}", shot.name, r.0, r.1, pixels(r.2));
    let mut wrong: Vec<String> = gone.into_iter().map(|r| said("the picture has", r)).collect();
    wrong.extend(new.into_iter().map(|r| said("we have", r)));
    if was.len() != is.len() {
        wrong.push(format!("{}: {} times and ids stood there, and {} do", shot.name, was.len(), is.len()));
    }
    let asides: Vec<_> = was.into_iter().chain(is).map(|r| covering(r.2)).collect();
    let past = answers::redrawn(&theirs, &scene.drawn(), [0, 0, size.0, size.1], &asides);
    wrong.extend(past.map(|why| format!("{}: {why}", shot.name)));
    wrong
}

fn judged(shot: &Shot, scene: &Scene) -> Vec<String> {
    let Some(theirs) = shot.studio(&shot.name) else { return Vec::new() };
    let size = scene.framed.size;
    let drawn = scene.drawn();
    // `NEUE_SHOTS_OUT=<folder>`: each window written there too, to be laid beside the studio's.
    if let Ok(out) = std::env::var("NEUE_SHOTS_OUT") {
        let png = drawn.encode().expect("a PNG");
        std::fs::write(std::path::Path::new(&out).join(format!("{}.png", shot.name)), png).expect("written");
    }
    // The trees read what stands behind a dialog too, so where that is not judged the dialog is held by its pixels.
    if let Some(parts) = shot.parts() {
        let judged = |part: Part| past(&theirs, &shifted(&drawn, part.moved), part.at, true);
        return parts.into_iter().filter_map(judged).map(|why| format!("{}: {why}", shot.name)).collect();
    }
    let alone = shot.ours_alone();
    let asides: Vec<_> = shot.aside().into_iter().chain(alone.iter().copied()).collect();
    let edge = milli([size.0, size.1, size.0, size.1]);
    let shows = |r: &Read| {
        let placed = shot.page != "ai" || !UNPLACED[..1].contains(&r.1.as_str());
        r.2[0] < r.2[2] && r.2[1] < r.2[3] && !dated(&r.1) && placed
    };
    let within = |(property, words, b): Read| (property, words, [0, 1, 2, 3].map(|i| b[i].clamp(0, edge[i])));
    let read = |all: Vec<Read>| -> BTreeSet<Read> { all.into_iter().map(within).filter(shows).collect() };
    let semantics = semantics_in_order(&folder_of(&shot.page).join(format!("{}.semantics.jsonl", shot.name)));
    let from = |mut all: Vec<Read>| {
        if let Some(first) = shot.read_from() {
            all.drain(..all.iter().position(|r| r.1 == first).expect("where it is read from"));
        }
        all
    };
    let (mut kotlin, mut rust) = (read(from(semantics)), read(from(ours(&scene.framed.lay_out()))));
    // What is on a slide is one picture here, and is held by its pixels.
    let slides = scene.framed.lay_out().targets(neue_pages::present::stand::DRAWN);
    let off = |r: &Read| !slides.iter().any(|(_, at)| holds(at.map(|v| (v * 1_000.0) as i64), r.2));
    kotlin.retain(off);
    rust.retain(off);
    if shot.page == "world" {
        // A name for the ground a menu is asked of: a screen reader needs one, and Kotlin's has none.
        rust.retain(|r| (r.0.as_str(), r.1.as_str()) != ("ContentDescription", "The desktop"));
    }
    let had = rust.len();
    rust.retain(|r| !alone.iter().any(|a| holds(milli(*a), r.2)));
    assert!(rust.len() < had || alone.is_empty(), "{}: nothing is ours alone", shot.name);
    if let Some(name) = shot.behind() {
        let theirs = read(semantics_at(&frame::folder().join(format!("{name}.semantics.jsonl"))).into_iter().collect());
        let ours = read(ours(&shot.without("start").scene().framed.lay_out()));
        kotlin.retain(|r| !theirs.contains(r));
        rust.retain(|r| !ours.contains(r));
    }
    if shot.says_over_all() {
        // Behind the pop-out's own paper stands the page, whose words are read with it. The studio's search says it has the
        // keys to the pool too, whose first card is raised there, where nobody sees it.
        let ours: BTreeSet<Read> = read(ours(&shot.without("studio").scene().framed.lay_out()));
        let raised = |r: &Read| r.2.iter().any(|edge| edge % 1_000 != 0);
        kotlin.retain(|r| !ours.contains(r) && !raised(r));
        rust.retain(|r| !ours.contains(r));
    }
    let said = |who: &str, r: &Read| format!("{}: {who} {} {:?} at {}", shot.name, r.0, r.1, pixels(r.2));
    crosses_agree(&mut kotlin, &mut rust);
    // Words set aside are the same ones, wherever among them each stands.
    let anywhere = |all: &BTreeSet<Read>| -> BTreeSet<Read> {
        let varies = shot.aside_varies();
        let loose = |r: &Read| (varies || r.0 == "Text") && asides.iter().any(|a| holds(milli(*a), r.2));
        let said = |r: &Read| {
            if varies { ("Text".to_string(), String::new(), [0; 4]) } else { (r.0.clone(), r.1.clone(), [0; 4]) }
        };
        all.iter().map(|r| if loose(r) { said(r) } else { r.clone() }).collect()
    };
    let (theirs_read, ours_read) = (anywhere(&kotlin), anywhere(&rust));
    let mut wrong: Vec<String> = theirs_read.difference(&ours_read).map(|r| said("the studio has", r)).collect();
    wrong.extend(ours_read.difference(&theirs_read).map(|r| said("we have", r)));
    // A code's modules are not the studio's ([`Shot::parts`]): only the words round it are held to them.
    if !shot.name.starts_with("qr") {
        let drawn = with_aside(&theirs, &drawn, &asides);
        wrong.extend(past(&theirs, &drawn, [0, 0, size.0, size.1], true).map(|why| format!("{}: {why}", shot.name)));
    }
    let words = theirs_read.iter().filter(|r| r.0 == "Text" && r.2 != [0; 4]);
    wrong.extend(
        words.filter_map(|r| past(&theirs, &drawn, covering(r.2), false)).map(|w| format!("{}: {w}", shot.name)),
    );
    let panel = asides.iter().map(|a| a[0]).filter(|left| *left > size.0 / 2).min().unwrap_or(0);
    if shot.page == "ai" {
        wrong.extend(bands(shot, &theirs, &with_aside(&theirs, &drawn, &asides), [panel, HEAD, size.0, size.1]));
    }
    wrong
}

/// The hints of Ai's box, which Kotlin composes and does not place where they have no room: its tree has them all the same.
const UNPLACED: [&str; 3] = [
    "Enter queues it \u{b7} Esc stops",
    "Tap Send to send \u{b7} Enter for a new line",
    "Ai is answering \u{b7} Queue to add",
];

/// See [`panel`].
const STALE: &str = "What is topping in the TCG right now?";

/// The same of Ai's panel alone, for a window whose page is not the studio's yet: a phone's is under the panel's own paper,
/// and a tablet's beside it (R7.11). The panel's words are those from its head on, which both trees end with.
pub fn panel(shot: &Shot) -> Vec<String> {
    let there = shot.studio(&shot.name).is_some() || answers::writing();
    if there { or_written(shot, &shot.scene(), panel_judged) } else { Vec::new() }
}

fn panel_judged(shot: &Shot, scene: &Scene) -> Vec<String> {
    let Some(theirs) = shot.studio(&shot.name) else { return Vec::new() };
    let size = scene.framed.size;
    let drawn = scene.drawn();
    if let Ok(out) = std::env::var("NEUE_SHOTS_OUT") {
        let png = drawn.encode().expect("a PNG");
        std::fs::write(std::path::Path::new(&out).join(format!("{}.png", shot.name)), png).expect("written");
    }
    let asides = shot.aside();
    let edge = milli([size.0, size.1, size.0, size.1]);
    let own = |all: Vec<Read>| -> BTreeSet<Read> {
        let from = all.iter().position(|r| r.0 == "ContentDescription" && r.1 == "Ai").expect("the panel's head");
        let within = |(what, words, b): Read| (what, words, [0, 1, 2, 3].map(|i| b[i].clamp(0, edge[i])));
        let shows = |r: &Read| r.2[0] < r.2[2] && r.2[1] < r.2[3] && !dated(&r.1);
        let judged = |r: &Read| !asides.iter().any(|a| holds(milli(*a), r.2));
        all.into_iter().skip(from).map(within).filter(shows).filter(judged).collect()
    };
    let file = folder_of(&shot.page).join(format!("{}.semantics.jsonl", shot.name));
    let (kotlin, rust) = (own(semantics_in_order(&file)), own(ours(&scene.framed.lay_out())));
    let said = |who: &str, r: &Read| format!("{}: {who} {} {:?} at {}", shot.name, r.0, r.1, pixels(r.2));
    // A tag of the greeting that the strip has pushed under the box: Kotlin's tree keeps the place it had before that.
    let stale = |r: &Read| ["course-watch-phone", "replays-phone"].contains(&shot.name.as_str()) && r.1 == STALE;
    let unplaced = |r: &&Read| !UNPLACED.contains(&r.1.as_str()) && !stale(r);
    let mut wrong: Vec<String> = kotlin.difference(&rust).filter(unplaced).map(|r| said("the studio has", r)).collect();
    wrong.extend(rust.difference(&kotlin).map(|r| said("we have", r)));
    let head = kotlin.iter().map(|r| r.2[0]).min().unwrap_or(0) / 1_000;
    let area = [if shot.arg("form").is_some() { 0 } else { head as i32 }, 0, size.0, size.1];
    // The window's bar stands over a tablet's page and over the panel beside it.
    let area = if area[0] > 0 { [area[0], 48 * size.0 / 1_280, area[2], area[3]] } else { area };
    let drawn = with_aside(&theirs, &drawn, &asides);
    wrong.extend(past(&theirs, &drawn, area, true).map(|why| format!("{}: {why}", shot.name)));
    wrong.extend(bands(shot, &theirs, &drawn, area));
    let words = kotlin.iter().filter(|r| r.0 == "Text").filter(unplaced);
    wrong.extend(
        words.filter_map(|r| past(&theirs, &drawn, covering(r.2), false)).map(|w| format!("{}: {w}", shot.name)),
    );
    wrong
}

/// A chart's marks and the words among them are drawn and never read, so each band of the panel a line tall is held as a word is.
fn bands(shot: &Shot, theirs: &Picture, drawn: &Picture, [left, top, right, bottom]: [i32; 4]) -> Vec<String> {
    if !shot.name.starts_with("charts") {
        return Vec::new();
    }
    let tall = (LINE * shot.number("density", 1.0)) as usize;
    let band = |y: i32| past(theirs, drawn, [left, y, right, (y + tall as i32).min(bottom)], false);
    (top..bottom).step_by(tall).filter_map(band).map(|why| format!("{}: a band at {why}", shot.name)).collect()
}

/// Where the conversation begins on a desk, under the head and what teaches.
const HEAD: i32 = 128;
/// How tall a band is, in dp.
const LINE: f32 = 20.0;

/// Whether `outer` holds the whole of `inner`.
fn holds(outer: [i64; 4], inner: [i64; 4]) -> bool {
    outer[0] <= inner[0] && outer[1] <= inner[1] && inner[2] <= outer[2] && inner[3] <= outer[3]
}

/// The crosses of cards that fail taken out of both trees, each of the studio's with the one of ours about the same middle:
/// Kotlin's is a letter of whatever font the system has, read as words as wide as that letter, and ours is drawn and read as
/// the square it stands in (`faces::crossed`).
fn crosses_agree(kotlin: &mut BTreeSet<Read>, rust: &mut BTreeSet<Read>) {
    let theirs: Vec<Read> = kotlin.iter().filter(|r| r.1 == "\u{2715}").cloned().collect();
    for cross in theirs {
        let same = |r: &&Read| {
            r.1 == cross.1
                && r.2[1] == cross.2[1]
                && r.2[3] == cross.2[3]
                && holds([r.2[0], 0, r.2[2], 1], [cross.2[0], 0, cross.2[2], 1])
        };
        if let Some(own) = rust.iter().find(same).cloned() {
            rust.remove(&own);
            kotlin.remove(&cross);
        }
    }
}

/// `ours` as it is read `by` pixels right and down of each place.
fn shifted(ours: &Picture, by: (i32, i32)) -> Picture {
    let mut out = ours.clone();
    for y in 0..ours.height() {
        for x in 0..ours.width() {
            let from = (x.saturating_add_signed(by.0), y.saturating_add_signed(by.1));
            out.set_rgb(x, y, ours.rgb(from.0.min(ours.width() - 1), from.1.min(ours.height() - 1)));
        }
    }
    out
}

/// `ours` with what is set aside as `theirs` has it, so none of it counts in how much differs.
fn with_aside(theirs: &Picture, ours: &Picture, asides: &[[i32; 4]]) -> Picture {
    let mut out = ours.clone();
    for area in asides {
        let [left, top, right, bottom] = area.map(|v| v as u32);
        for (x, y) in (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y))) {
            out.set_rgb(x, y, theirs.rgb(x, y));
        }
    }
    out
}

#[test]
fn what_moves_is_a_time_or_a_made_id() {
    let id = "against 8f57154d-9f5d-45b3-a593-bbe81c978f3b (3 points)";
    for words in ["03:16 · 0:05", "· 49 ms", id, "world://runs/my2h1d3m", "Just now", "2 days ago"] {
        assert!(moving(words), "{words}");
    }
    for words in ["Main 40", "2 : 1", "world://boards/1", "4-4-4", "Going first: 3"] {
        assert!(!moving(words), "{words}");
    }
}
