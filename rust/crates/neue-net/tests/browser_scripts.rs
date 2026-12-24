//! The scripts the study's browser runs are Kotlin's own (`PageScripts.kt`), to the letter: read out of its source, put
//! together as Kotlin puts them together, and laid beside the files here.

use std::fs;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// `trimIndent()`: the first and last lines let go of when blank, and the least margin taken off the rest.
fn trim_indent(text: &str) -> String {
    let mut lines: Vec<&str> = text.split('\n').collect();
    let margin = |l: &&str| l.len() - l.trim_start_matches(' ').len();
    let least = lines.iter().filter(|l| !l.trim_matches(' ').is_empty()).map(margin).min().unwrap_or(0);
    if lines.first().is_some_and(|l| l.trim_matches(' ').is_empty()) {
        lines.remove(0);
    }
    if lines.last().is_some_and(|l| l.trim_matches(' ').is_empty()) {
        lines.pop();
    }
    lines.iter().map(|l| l.get(least..).unwrap_or_default()).collect::<Vec<_>>().join("\n")
}

/// `startListening` as its file is called.
fn file(name: &str) -> String {
    if name.chars().all(|c| c == '_' || c.is_ascii_uppercase()) {
        return name.to_ascii_lowercase();
    }
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

#[test]
fn every_script_is_kotlins_to_the_letter() {
    let kotlin = root().join("../../../app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/browser/PageScripts.kt");
    let source = fs::read_to_string(kotlin).expect("PageScripts.kt");
    let mut find = String::new();
    let mut held = Vec::new();
    let mut rest = source.as_str();
    while let Some((head, tail)) = rest.split_once("= \"\"\"") {
        let (body, after) = tail.split_once("\"\"\"").expect("its end");
        let line = head.lines().last().expect("a declaration");
        let name = line.split_once("val ").or_else(|| line.split_once("fun ")).expect("a name").1;
        let name = name.split([' ', '(']).next().expect("a name");
        let body = body.replace("$FIND_VIDEO", &find).replace("$REF", "data-nmt-ref").replace("$PIC", "data-nmt-pic");
        let mut body = body;
        for (value, stands) in [("$x", "%x%"), ("$y", "%y%"), ("$rate", "%rate%"), ("$ref", "%ref%")] {
            body = body.replace(value, stands);
        }
        let body = if after.starts_with(".trimIndent()") { trim_indent(&body) } else { body };
        if name == "FIND_VIDEO" {
            find = body;
        } else {
            if name == "centre" {
                held.push(file(name));
                rest = after;
                continue;
            }
            let here = root().join("src/browser/scripts").join(format!("{}.js", file(name)));
            let ours = fs::read_to_string(&here).unwrap_or_else(|why| panic!("{}: {why}", here.display()));
            assert_eq!(ours, body, "{name} is not what Kotlin runs");
            held.push(file(name));
        }
        rest = after;
    }
    let mut files: Vec<String> = fs::read_dir(root().join("src/browser/scripts"))
        .expect("the scripts")
        .map(|f| f.expect("a file").file_name().to_string_lossy().trim_end_matches(".js").to_string())
        .collect();
    // Where to press is asked of `press.js`, which says besides what the press would reach.
    held.retain(|name| name != "centre");
    files.sort();
    held.sort();
    assert_eq!(files, held, "a script of ours that Kotlin has not, or one of its left out");
    for short in ["HTML = \"document.documentElement.outerHTML\"", "RATIO = \"window.devicePixelRatio || 1\""] {
        assert!(source.contains(short), "{short}");
    }
    assert!(
        source.contains(
            "\"window.scrollBy(0, ${if (down) \"\" else \"-\"}Math.round(window.innerHeight * 0.85)); true\""
        )
    );
}
