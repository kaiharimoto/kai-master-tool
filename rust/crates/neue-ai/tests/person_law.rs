//! What only the person does: starting a swarm or a campaign, keeping and undoing what was written, answering what waits, and a
//! schedule's yes. Each is a function of the engine's, so the law is who calls it: the files named here, which are the person's
//! own hand, their paired phone's signed word, or the engine beneath them. What the window's screens ask of the app is
//! `neue-pages/tests/crews_law.rs`'s. No tool, action or prompt ever does.

use std::fs;
use std::path::{Path, PathBuf};

use neue_core::kotlin;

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

/// The app's own answer to the page's presses (`neue_pages::ai::crews::Engine`): who may ask it is
/// `neue-pages/tests/crews_law.rs`'s.
const APP: &str = "neue-runs/src/crews.rs";

/// Claude at the desk, for the person (`neue_operator::desk::CrewRuns`): what may ask it is `neue-operator/tests/law.rs`'s.
const AT_DESK: &str = "neue-runs/src/desk_crews.rs";

/// What a call reads like once its white space is gone, and who may make it.
const LAW: [(&str, &[&str]); 22] = [
    ("start_swarm(", &["neue-ai/src/crews/start.rs", APP]),
    (".begins.begin(", &[]),
    ("reviews().keep(", &["neue-ai/src/remote/standing.rs"]),
    ("reviews().keep_pressed(", &[APP]),
    ("reviews().undo(", &["neue-ai/src/remote/standing.rs", APP]),
    // By a hand that is named: the phone's with no name, and Claude's at the desk.
    ("reviews().undo_by(", &["neue-ai/src/remote/standing.rs"]),
    ("tray().reply(", &["neue-ai/src/remote/on_desk.rs", APP, AT_DESK]),
    // Begun in the person's name by Claude at their desk, and by nobody else.
    (".starts(brief,", &[AT_DESK]),
    (".claude_says(conversation,task,", &[AT_DESK]),
    (".decides((campaign,", &[AT_DESK]),
    ("schedules().confirm_again(", &[]),
    ("schedules.confirm_again(", &["neue-ai/src/crews/schedule_runs.rs"]),
    ("schedules().confirm_from_remote(", &["neue-ai/src/remote/standing.rs"]),
    ("schedules().delete(", &[APP]),
    ("schedules().add(", &[]),
    ("schedules.add(", &["neue-ai/src/crews/schedule_runs.rs"]),
    (".confirm_schedule(", &[APP]),
    ("schedules().take_over(", &[]),
    ("schedules.take_over(", &["neue-ai/src/crews/schedule_runs.rs"]),
    (".take_schedule_over(", &[APP]),
    ("sleep.decide(", &["neue-runs/src/brains.rs"]),
    (".reverse_batch(", &["neue-ai/src/remote/desk.rs", "neue-ai/src/remote/on_desk.rs"]),
];

#[test]
fn only_the_persons_own_hand_starts_keeps_undoes_and_answers() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the crates");
    let mut files = Vec::new();
    for of in fs::read_dir(crates).expect("the crates").flatten() {
        let src = of.path().join("src");
        if src.is_dir() {
            sources(&src, &mut files);
        }
    }
    assert!(files.len() > 500, "{}", files.len());
    let mut wrong = Vec::new();
    for file in files {
        let name = file.strip_prefix(crates).expect("beneath").to_string_lossy().replace('\\', "/");
        let text = fs::read_to_string(&file).expect("read");
        let text: String = text.lines().filter(|line| !kotlin::trim_start(line).starts_with("//")).collect();
        let text: String = text.split_whitespace().collect();
        for (call, may) in LAW {
            if text.contains(call) && !may.contains(&name.as_str()) {
                wrong.push(format!("{name} calls {call}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
