//! Every picture kept under `fixtures/ui/` is of a state that is named, every state named has its picture and its words, and each is drawn
//! by a test that holds it to them. A state left out of the drawing passes unseen otherwise: two of the World's did. Read off the files'
//! names and the tests' own text, in a moment; whether what is drawn is right is the shots' own tests' to say.

use neue_pages_common as common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use common::decks::{folder_of, shots_of};
use common::{frame, gestures};
use neue_pages::scene;

type Names = BTreeSet<String>;

/// Who draws the shots of each folder with a `shots.json`. Whoever adds a folder names its test here.
const DRAWN: [(&str, &str); 21] = [
    ("ai", "ai_shots.rs"),
    ("building", "building_shots.rs"),
    ("decks", "decks_shots.rs"),
    ("duel", "duel_shots.rs"),
    ("effects", "effects_shots.rs"),
    ("foil", "foil_shots.rs"),
    ("format", "webs_shots.rs"),
    ("frame", "frame.rs"),
    ("mapper", "mapper_shots.rs"),
    ("prep", "webs_shots.rs"),
    ("present", "present_shots.rs"),
    ("reader", "reader_shots.rs"),
    ("rules", "webs_shots.rs"),
    ("settings", "settings_shots.rs"),
    ("setup", "ai_setup_shots.rs"),
    ("shootout", "webs_shots.rs"),
    ("siding", "webs_shots.rs"),
    ("takes", "present_takes_shots.rs"),
    ("ways", "ways_shots.rs"),
    ("world", "world_shots.rs"),
    ("zen", "zen_shots.rs"),
];

/// What a test may choose among its shots: one asked for by name from outside; two halves, each judged its own way; those with no picture,
/// which it then says; and a few looked at closer beside the whole.
const CHOSEN: [&str; 8] = [
    "|s| only.as_ref().is_none_or(|only| s.name == *only)",
    "|shot| !touched(shot)",
    "touched",
    "|shot| !shot.of_the_deck()",
    "|shot| shot.of_the_deck()",
    "undrawn",
    "|s| s.studio(&s.name).is_none()",
    "|s| s.name.starts_with(\"dice\") || s.name.starts_with(\"chance\")",
];

/// What passes a shot by with no word of which.
const PASSED: [&str; 9] = [
    ".skip(",
    ".take(",
    ".skip_while(",
    ".take_while(",
    ".filter_map(",
    ".step_by(",
    ".nth(",
    ".truncate(",
    ".retain(",
];

/// Where a test goes by a shot in a loop over them, and why it may.
const GONE_BY: [(&str, usize, &str); 3] = [
    ("decks_shots.rs", 4, "one that was just written, has no picture or has said what is wrong of it"),
    ("world_shots.rs", 2, "a board drawn alone, which its window's own test draws too"),
    ("zen_shots.rs", 2, "one just judged as a window is, and one with no picture"),
];

/// Pictures beside a folder's shots that no list there names: what each is called or begins with, and the test that draws it.
const BESIDE: [(&str, &str, &str); 13] = [
    ("ai", "chessy-copies-", "tests/chessy_crew.rs"),
    ("ai", "chessy-drawer-parts", "tests/chessy_room.rs"),
    ("ai", "chessy-gifts-", "src/chessy/gifts.rs"),
    ("ai", "chessy-marks", "tests/chessy.rs"),
    ("ai", "chessy-moods", "tests/chessy.rs"),
    ("ai", "chessy-poses", "tests/chessy.rs"),
    ("ai", "chessy-room-parts", "tests/chessy_room.rs"),
    ("ai", "chessy-says", "src/chessy/say.rs"),
    ("ai", "chessy-touch-", "src/chessy/ink.rs"),
    ("ai", "chessy-toys-", "src/chessy/toys.rs"),
    ("ai", "marks-", "tests/ai_face.rs"),
    ("ai", "takeover-", "tests/chessy_takeover.rs"),
    ("present", "kind-", "tests/present_slides.rs"),
];

/// Folders whose pictures are no states of a page: the scenes' cards, and what `cargo xtask kit-page` and `specimen` hold to their lists.
const NO_STATES: [&str; 6] = ["bound", "builder/art", "foil/scene", "kit", "qr", "specimen"];

fn source(file: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(file)).unwrap_or_else(|why| panic!("{file}: {why}"))
}

fn names<S: Into<String>>(all: impl IntoIterator<Item = S>) -> Names {
    all.into_iter().map(Into::into).collect()
}

/// The pictures in `folder` and the trees of words, by their names.
fn kept(folder: &str) -> (Names, Names) {
    let (mut pictures, mut words) = (Names::new(), Names::new());
    for entry in fs::read_dir(folder_of(folder)).expect(folder).flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(stem) = name.strip_suffix(".png") {
            pictures.insert(stem.to_string());
        } else if let Some(stem) = name.strip_suffix(".semantics.jsonl") {
            words.insert(stem.to_string());
        }
    }
    (pictures, words)
}

/// What is wrong between the states `named` in `folder` and what is kept there; `alone` names those of a picture with no words.
fn apart(folder: &str, named: &Names, alone: &Names, (pictures, words): &(Names, Names)) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut each = |names: Vec<&String>, why: &str| wrong.extend(names.iter().map(|n| format!("{folder}/{n}: {why}")));
    let every: Names = named.union(alone).cloned().collect();
    each(every.difference(pictures).collect(), "a state with no picture");
    each(pictures.difference(&every).collect(), "a picture of no state");
    each(named.difference(words).collect(), "a state with no words");
    each(words.difference(named).collect(), "words of no state");
    wrong
}

/// The statements of a test's `text` that go over its shots, each from there to its end.
fn over_shots(text: &str) -> impl Iterator<Item = &str> {
    let ends = |rest: &str| [rest.find(';'), rest.find(" {\n")].into_iter().flatten().min().unwrap_or(rest.len());
    text.match_indices("shots").map(move |(at, _)| &text[at..at + ends(&text[at..])])
}

/// What is chosen by each `filter(…)` of `body`, in its own words.
fn filters(body: &str) -> Vec<String> {
    let inside = |rest: &str| {
        let mut open = 1;
        let end = rest.find(|c| {
            open += i32::from(c == '(') - i32::from(c == ')');
            open == 0
        });
        rest[..end.unwrap_or(rest.len())].split_whitespace().collect::<Vec<_>>().join(" ")
    };
    body.match_indices(".filter(").map(|(at, dot)| inside(&body[at + dot.len()..])).collect()
}

/// Why `folder`'s shots are not all drawn by the test whose `text` this is, where they are not.
fn undrawn(folder: &str, text: &str) -> Option<String> {
    let asks = format!("shots_of(\"{folder}\")");
    let asked = text.contains(&asks)
        || text.contains("common::decks::{Shot, folder_of, shots}") && folder == "decks"
        || text.contains("shots_of)") && text.contains(&format!("\"{folder}\""));
    if !asked {
        return Some(format!("{folder}: its test asks for none of its shots"));
    }
    if !["compare::window", "compare::scene"].iter().any(|judge| text.contains(judge)) {
        return Some(format!("{folder}: its test holds nothing to its pictures"));
    }
    let chosen = over_shots(text).flat_map(filters);
    let passed: Vec<&str> =
        over_shots(text).flat_map(|on| PASSED.into_iter().filter(|word| on.contains(word))).collect();
    if !passed.is_empty() {
        return Some(format!("{folder}: shots passed by with {passed:?}"));
    }
    let left: BTreeSet<String> = chosen.filter(|of| !CHOSEN.contains(&of.as_str())).collect();
    (!left.is_empty()).then(|| format!("{folder}: shots left out of the drawing by {left:?}"))
}

/// Every folder under `fixtures/ui`, by its path there.
fn folders(at: &str, all: &mut Names) {
    for entry in fs::read_dir(folder_of(at)).expect("a folder").flatten().filter(|e| e.path().is_dir()) {
        let name = entry.file_name().to_string_lossy().into_owned();
        let own = if at.is_empty() { name } else { format!("{at}/{name}") };
        folders(&own, all);
        all.insert(own);
    }
}

/// The states of a folder that has a list of another kind.
fn listed(folder: &str) -> Option<Names> {
    let script = |form: &str| {
        let text = fs::read_to_string(folder_of("companion").join(format!("{form}.txt"))).expect("a script");
        names(text.lines().filter_map(|line| line.strip_prefix("shot ")))
    };
    match folder {
        "builder/shots" => Some(names(scene::Shot::ALL.map(scene::Shot::name))),
        "builder/gestures" => Some(names(gestures::scripts().into_iter().map(|s| s.name))),
        "companion/phone" => Some(script("phone")),
        "companion/lying" => Some(script("lying")),
        _ => None,
    }
}

#[test]
fn every_picture_has_a_state_and_every_state_a_picture() {
    let mut all = Names::new();
    folders("", &mut all);
    let mut wrong = Vec::new();
    let mut looked = 0;
    for folder in &all {
        let there = kept(folder);
        if folder_of(folder).join("shots.json").exists() {
            let shots = shots_of(folder);
            let listed = names(shots.iter().map(|s| s.name.as_str()));
            assert_eq!(listed.len(), shots.len(), "{folder}: two states of one name");
            // A deck's own picture is no window, and has no words: each such state has it in both its shapes.
            let (decks, windows): (Vec<_>, Vec<_>) = shots.iter().partition(|s| s.of_the_deck());
            let windows = names(windows.iter().map(|s| s.name.as_str()));
            let mut alone =
                names(decks.iter().flat_map(|s| ["picture", "list"].map(|as_a| format!("{}-deckshot-{as_a}", s.name))));
            let beside = |name: &&String| BESIDE.iter().any(|(of, begins, _)| of == folder && name.starts_with(begins));
            alone.extend(there.0.difference(&listed).filter(beside).cloned());
            wrong.extend(apart(folder, &windows, &alone, &there));
        } else if let Some(states) = listed(folder) {
            wrong.extend(apart(folder, &states, &Names::new(), &there));
        } else if !NO_STATES.iter().any(|of| Path::new(folder).starts_with(of)) {
            wrong.extend(apart(folder, &Names::new(), &Names::new(), &there));
        }
        looked += there.0.len();
    }
    assert!(looked > 900, "{looked} pictures were looked at");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_state_is_drawn_by_a_test() {
    let mut all = Names::new();
    folders("", &mut all);
    let with_shots = names(all.iter().filter(|f| folder_of(f).join("shots.json").exists()).cloned());
    assert_eq!(with_shots, names(DRAWN.map(|(folder, _)| folder)), "each folder of shots has its test named");
    let texts: BTreeMap<&str, String> =
        DRAWN.iter().map(|(_, file)| (*file, source(&format!("tests/{file}")))).collect();
    // The frame's are a list of their own, whose sizes are not said in the shots.
    let named = DRAWN.iter().filter(|(folder, _)| *folder != "frame");
    let mut wrong: Vec<String> = named.filter_map(|(folder, file)| undrawn(folder, &texts[file])).collect();
    let own = names(frame::SHOTS.iter().map(|s| s.name));
    assert_eq!(own, names(shots_of("frame").into_iter().map(|s| s.name)), "the frame's two lists");
    for (file, text) in &texts {
        let may = GONE_BY.iter().find(|(of, ..)| of == file).map_or(0, |(_, times, _)| *times);
        // One with no picture is said by the first of these tests.
        let goes = |line: &&str| line.contains("continue") && !line.contains("shot.studio(&shot.name)");
        let times = text.lines().filter(goes).count();
        if times != may {
            wrong.push(format!("{file}: goes by a shot in {times} places, and {may} are known"));
        }
    }
    // A test that is not run on the way, or whose judged parts are none, draws nothing.
    wrong
        .extend(texts.iter().filter(|(_, text)| text.contains("#[ignore")).map(|(file, _)| format!("{file}: ignored")));
    for (folder, _) in DRAWN {
        for shot in shots_of(folder) {
            let size = (shot.number("width", 1920.0) as i32, shot.number("height", 1080.0) as i32);
            let Some(parts) = shot.parts() else { continue };
            let within = |at: [i32; 4]| {
                0 <= at[0] && at[0] < at[2] && at[2] <= size.0 && 0 <= at[1] && at[1] < at[3] && at[3] <= size.1
            };
            if parts.is_empty() || !parts.iter().all(|part| within(part.at)) {
                wrong.push(format!("{folder}/{}: a part that is none of its window", shot.name));
            }
        }
    }
    for (folder, begins, file) in BESIDE {
        if !kept(folder).0.iter().any(|name| name.starts_with(begins))
            || !source(file).contains(begins.trim_end_matches('-'))
        {
            wrong.push(format!("{folder}/{begins}…: {file} draws none of it"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Each way a picture could pass unseen is noticed.
#[test]
fn what_passes_unseen_is_noticed() {
    let of = |all: &[&str]| names(all.iter().copied());
    let none = Names::new();
    let told = |named: &[&str], alone: &[&str], there: (&[&str], &[&str])| {
        apart("f", &of(named), &of(alone), &(of(there.0), of(there.1)))
    };
    assert_eq!(told(&["a", "b"], &["c"], (&["a", "b", "c"], &["a", "b"])), Vec::<String>::new());
    assert_eq!(told(&["a", "b"], &[], (&["a"], &["a", "b"])), ["f/b: a state with no picture"]);
    assert_eq!(told(&["a"], &[], (&["a", "b"], &["a"])), ["f/b: a picture of no state"]);
    assert_eq!(told(&["a"], &[], (&["a"], &[])), ["f/a: a state with no words"]);
    assert_eq!(told(&[], &["a"], (&["a"], &["a"])), ["f/a: words of no state"]);
    assert_eq!(apart("f", &none, &none, &(of(&["a"]), none.clone())).len(), 1, "a folder nobody knows");

    let test =
        |body: &str| format!("use x;\n\n#[test]\nfn one() {{\n{body}\n}}\n\nfn other() {{ y.filter(|z| z.is()) }}\n");
    let whole = "let wrong = shots_of(\"f\").iter().flat_map(compare::window);";
    assert_eq!(undrawn("f", &test(whole)), None);
    let some = "let wrong = shots_of(\"f\").iter()\n.filter(|s| here(s)).flat_map(compare::window);";
    assert_eq!(undrawn("f", &test(some)).as_deref(), Some("f: shots left out of the drawing by {\"|s| here(s)\"}"));
    let but_one = "let wrong = shots_of(\"f\").into_iter().skip(1).flat_map(compare::window);";
    assert!(undrawn("f", &test(but_one)).is_some_and(|why| why.contains("passed by")));
    assert!(undrawn("g", &test(whole)).is_some_and(|why| why.contains("none of its shots")));
    assert!(undrawn("f", &test("shots_of(\"f\").len();")).is_some_and(|why| why.contains("nothing to its pictures")));
}
