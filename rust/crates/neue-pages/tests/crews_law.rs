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

const BLOCK: &str = "ai/crews/block.rs";
const RUNS: &str = "pages/settings/running.rs";
const SLEEP: &str = "ai/memory/sleep.rs";
const SWARM: &str = "pages/settings/swarm.rs";

/// What asks, and where it may: a press's own file. Sleep's are the brain's pane's.
const LAW: [(&str, &[&str]); 20] = [
    ("engine.start(", &["ai/crew/start.rs"]),
    ("engine.keep(", &[BLOCK]),
    ("engine.undo(", &[BLOCK]),
    ("engine.reply(", &[BLOCK]),
    ("engine.resume(", &[BLOCK]),
    ("engine.confirm(", &[RUNS]),
    ("engine.pause(", &[RUNS]),
    ("engine.delete(", &[RUNS]),
    ("sleeps.decide(", &[SLEEP]),
    ("sleeps.light(", &[SLEEP]),
    ("sleeps.with_ai(", &[SLEEP]),
    ("sleeps.deep(", &[SLEEP]),
    ("swarm.start(", &["ai/swarm/start.rs"]),
    ("swarm.reverse(", &["ai/swarm/journal.rs"]),
    ("swarm.study_line(", &[SWARM]),
    ("swarm.pause(", &[SWARM]),
    ("swarm.go_on(", &[SWARM]),
    ("swarm.stop(", &[SWARM]),
    ("swarm.switched(", &[SWARM]),
    ("swarm.keep_awake(", &[SWARM]),
];

/// Who may have what runs them at all: another name for it would be another way round the list.
const HOLDS: [&str; 11] = [
    "ai/crew/listed.rs",
    "ai/crew/schedules.rs",
    "ai/crew/start.rs",
    "ai/crews/mod.rs",
    "ai/hands.rs",
    "ai/swarm/journal.rs",
    "ai/swarm/start.rs",
    BLOCK,
    RUNS,
    SLEEP,
    SWARM,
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
