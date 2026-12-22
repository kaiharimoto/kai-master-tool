//! `InsightLawTest`: no miner and no hypothesis reads the exam, a held-out replay or the Mapper's gate set.

use std::fs;
use std::path::Path;

/// What holds an exam's answers, in Kotlin's names and the port's.
const HELD_OUT: &[&str] = &[
    "ExamLog",
    "ReplayExam",
    "AuthorExam",
    "CourseExams",
    "GateSet",
    "GateRun",
    "DbReplay",
    "ReplayLibrary",
    "exam_log",
    "replay_exam",
    "author_exam",
    "course_exams",
    "gate_set",
    "gate_run",
    "db_replay",
    "replay_library",
    "ai::exam",
    "mapper::train",
];

#[test]
fn the_exam_is_never_mined() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../neue-core/src/ai/brain/insight");
    let files: Vec<_> = fs::read_dir(&dir).expect("the insight folder").map(|f| f.expect("a file").path()).collect();
    assert!(files.len() >= 4, "read {} files", files.len());
    for f in files {
        let text = fs::read_to_string(&f).expect("a source file");
        for word in HELD_OUT {
            assert!(!text.contains(word), "{} reads {word}", f.display());
        }
    }
}
