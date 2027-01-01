//! What decides of the crews is the person's own press: which files ask it of whatever runs them (`ai/crews/mod.rs`). No tool,
//! no action of the app's and nothing that ticks by itself does.

use std::fs;
use std::path::{Path, PathBuf};

fn sources(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("a folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

const TRAY: &str = "tray/writes.rs";
/// What Heavy Swarm wrote and the tray asks about.
const DRAFTS: &str = "tray/drafts.rs";
const BLOCK: &str = "ai/crews/block.rs";
const RUNS: &str = "pages/settings/running.rs";
const SLEEP: &str = "ai/memory/sleep.rs";
const SWARM: &str = "pages/settings/swarm.rs";

/// What asks, and where it may: a press's own file. Sleep's are the brain's pane's.
const LAW: [(&str, &[&str]); 31] = [
    ("engine.start(", &["ai/crew/start.rs"]),
    // The review's own controls, and the person's yes and no in the tray (`tray.rs` holds who gives those).
    ("engine.keep(", &[BLOCK, TRAY]),
    ("engine.undo(", &[BLOCK, TRAY]),
    // The person's yes in the tray taken back.
    ("engine.takes_out(", &[TRAY]),
    // What goes in with nobody's Keep: the app's own judge of what it would have written itself, and no other.
    ("engine.proves(", &[TRAY]),
    // A night's page has the block's own Undo.
    ("block::undoes(", &["nights/dialog.rs"]),
    ("engine.reply(", &[BLOCK]),
    ("engine.resume(", &[BLOCK]),
    ("engine.confirm(", &[RUNS]),
    ("engine.pause(", &[RUNS]),
    ("engine.delete(", &[RUNS]),
    // A conversation's own Delete, whose crew's files go with it.
    ("engine.gone(", &["ai/hands.rs"]),
    ("sleeps.decide(", &[SLEEP]),
    ("sleeps.light(", &[SLEEP]),
    ("sleeps.with_ai(", &[SLEEP]),
    ("sleeps.deep(", &[SLEEP]),
    // Forget everything, asked on a card of its own.
    ("engine.forget(", &["ai/memory.rs"]),
    ("swarm.start(", &["ai/swarm/start.rs"]),
    ("swarm.stops_at(", &["ai/swarm/amount.rs"]),
    ("swarm.reverse(", &["ai/swarm/journal.rs"]),
    ("swarm.agree(", &["ai/swarm/journal.rs"]),
    // The tray's yes or no to a draft that was held over, which its own dialog alone asks for.
    ("swarm.answer(", &[DRAFTS]),
    ("drafts::answer(", &["tray/dialog.rs"]),
    ("swarm.study_line(", &[SWARM]),
    ("swarm.pause(", &[SWARM]),
    ("swarm.go_on(", &[SWARM]),
    ("swarm.stop(", &[SWARM]),
    ("swarm.switched(", &[SWARM]),
    ("swarm.keep_awake(", &[SWARM]),
    ("swarm.login_start(", &[SWARM]),
    // Good, Not good and Not now, which Claude reads and nobody gives for the person.
    ("feedback::tap(", &[BLOCK, "ai/swarm/journal.rs"]),
];

/// Who may have what runs them at all: another name for it would be another way round the list.
const HOLDS: [&str; 16] = [
    "ai/crew/listed.rs",
    "ai/crew/schedules.rs",
    "ai/crew/start.rs",
    "ai/crews/mod.rs",
    "ai/hands.rs",
    "ai/memory.rs",
    "ai/swarm/amount.rs",
    "ai/swarm/journal.rs",
    // A deck that is deleted, here or on another device, ends what studies it, and decides nothing else.
    "ai/swarm/mod.rs",
    "ai/swarm/start.rs",
    BLOCK,
    DRAFTS,
    RUNS,
    SLEEP,
    SWARM,
    TRAY,
];

#[test]
fn what_decides_of_the_crews_is_the_persons_own_press() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&src, &mut files);
    assert!(files.len() > 200, "{}", files.len());
    let mut wrong = Vec::new();
    let mut met = vec![false; LAW.len()];
    for file in files {
        let name = file.strip_prefix(&src).expect("beneath").to_string_lossy().replace('\\', "/");
        let text = fs::read_to_string(&file).expect("read");
        let text: String = text.lines().filter(|line| !neue_core::kotlin::trim_start(line).starts_with("//")).collect();
        let text: String = text.split_whitespace().collect();
        for (at, (call, may)) in LAW.iter().enumerate() {
            if text.contains(call) {
                met[at] = true;
                if !may.contains(&name.as_str()) {
                    wrong.push(format!("{name} calls {call}"));
                }
            }
        }
        // `hears.rs` stops a conversation left and restores one come to, and decides nothing.
        let has =
            ["crews::engine(", "super::engine(", "crews::swarm(", "crews::swarms(", "crews::does(", "crews::sleeps("];
        let own = HOLDS.contains(&name.as_str()) || name == "ai/crews/hears.rs";
        if !own && has.iter().any(|way| text.contains(way)) {
            wrong.push(format!("{name} has what runs the crews"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    let never: Vec<&str> = LAW.iter().zip(met).filter(|(_, met)| !met).map(|((call, _), _)| *call).collect();
    assert!(never.is_empty(), "nothing asks these any more: {never:?}");
}

/// A line of code without what stands between its quotes: a sentence may say *Campaigns*.
fn past_strings(line: &str) -> String {
    let (mut inside, mut escaped) = (false, false);
    // A quote written as a character begins none.
    let line = line.replace("'\"'", "");
    line.chars()
        .filter(|c| {
            let quote = *c == '"' && !escaped;
            escaped = *c == '\\' && !escaped;
            inside ^= quote;
            !inside && !quote
        })
        .collect()
}

/// Beside the page, only what answers its presses has the traits they are asked through: a tool that brought one in could keep
/// or start as the person does, by a name neither law looks for.
#[test]
fn nothing_else_of_the_app_can_ask_as_the_page_does() {
    const ANSWERS: [&str; 12] = [
        "neue-runs/src/brains.rs",
        "neue-runs/src/crews.rs",
        "neue-runs/src/crews_played_tests.rs",
        "neue-runs/src/crews_tests.rs",
        "neue-runs/src/evening_tests.rs",
        "neue-runs/src/evening_tests/whole_night_tests.rs",
        "neue-runs/src/evening_tests/whole_night_tests/week_tests.rs",
        "neue-runs/src/goals_tests.rs",
        "neue-runs/src/learning_tests.rs",
        "neue-runs/src/proving_tests.rs",
        "neue-runs/src/swarm_tests.rs",
        "neue-runs/src/whole_tests.rs",
    ];
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut wrong = Vec::new();
    let mut met = 0;
    for of in ["neue-app", "neue-runs", "neue-host", "neue-android", "neue-operator"] {
        let mut files = Vec::new();
        sources(&crates.join(of).join("src"), &mut files);
        assert!(!files.is_empty(), "{of}");
        for file in files {
            let name = file.strip_prefix(&crates).expect("beneath").to_string_lossy().replace('\\', "/");
            let text = fs::read_to_string(&file).expect("read");
            let words = |line: &str| {
                let line = past_strings(line);
                let mut words = line.split(|c: char| !c.is_alphanumeric() && c != '_');
                words.any(|word| ["Engine", "Campaigns", "Sleeps"].contains(&word))
            };
            let code = text.lines().filter(|line| !neue_core::kotlin::trim_start(line).starts_with("//"));
            let has = code.clone().any(words) || code.clone().any(|line| line.contains("crews::*"));
            let answers = ANSWERS.contains(&name.as_str());
            met += usize::from(has && answers);
            if has && !answers {
                wrong.push(name);
            }
        }
    }
    assert!(wrong.is_empty(), "these can press Start and Keep: {wrong:?}");
    assert_eq!(met, ANSWERS.len(), "each of them still does");
}
