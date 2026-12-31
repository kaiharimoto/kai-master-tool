//! Every run of Ai's that is traced has its model's calls counted though they are stopped (LATER 39): whoever begins a trace hands the
//! model it asks to `counted` or `counts`, or a call that was cut off would be in no trace again.

use std::fs;
use std::path::Path;

/// How a trace is begun, and how a model is counted, with the white space gone.
const BEGINS: &str = "races.begin(";
const COUNTS: [&str; 2] = [".counted(", ".counts("];

fn files(folder: &Path, out: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(folder).expect("a folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = fs::read_to_string(&path).expect("a source");
            let code: String = text.lines().filter(|l| !neue_core::kotlin::trim(l).starts_with("//")).collect();
            out.push((path.display().to_string(), code.split_whitespace().collect()));
        }
    }
}

#[test]
fn whoever_traces_a_run_counts_its_calls() {
    let mut all = Vec::new();
    for of in ["neue-ai", "neue-runs", "neue-pages", "neue-operator", "neue-app"] {
        files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(of).join("src"), &mut all);
    }
    let begins: Vec<_> = all.iter().filter(|(_, code)| code.contains(BEGINS)).collect();
    assert!(begins.len() >= 8, "it still finds them: {}", begins.len());
    let lets_go: Vec<_> = begins.iter().filter(|(_, code)| !COUNTS.iter().any(|c| code.contains(c))).collect();
    assert!(lets_go.is_empty(), "{:?}", lets_go.iter().map(|(name, _)| name).collect::<Vec<_>>());
}
