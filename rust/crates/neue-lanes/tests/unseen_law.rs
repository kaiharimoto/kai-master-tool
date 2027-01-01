//! No source holds a character that cannot be seen (IMPROVEMENTS 39): a line's or a paragraph's own separator, a mark of direction, a joiner or a
//! space of no width shows a reader something else than what runs. Written as an escape, `\u{200b}`, it is there to be read.

use std::path::{Path, PathBuf};

/// Where sources stand, from the repository's own folder, and what they end with.
const FOLDERS: [&str; 5] = ["rust/crates", "rust/packaging", "tools", ".github", "site"];
const SOURCES: [&str; 16] = [
    "rs", "py", "sh", "ps1", "cmd", "java", "js", "yml", "yaml", "toml", "html", "css", "sksl", "wxs", "plist",
    "desktop",
];

/// Whether `c` takes no room on a page, or moves what stands round it.
fn unseen(c: char) -> bool {
    matches!(c,
        '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}'
        | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{feff}'
        | '\u{ffa0}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e01ef}')
}

/// Each of them in `text`, by its line.
fn told(text: &str) -> Vec<(usize, char)> {
    let lines = text.split('\n').enumerate();
    lines.flat_map(|(n, line)| line.chars().filter(|c| unseen(*c)).map(move |c| (n + 1, c))).collect()
}

fn sources(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).expect("a folder").flatten() {
        let (path, kind) = (entry.path(), entry.file_type().expect("its kind"));
        let name = entry.file_name();
        // What a build leaves beside its sources is nobody's to read.
        if kind.is_dir() && !["target", "build", "node_modules", "__pycache__"].iter().any(|made| name == *made) {
            sources(&path, out);
        } else if kind.is_file() && path.extension().is_some_and(|e| SOURCES.iter().any(|of| e == *of)) {
            out.push(path);
        }
    }
}

#[test]
fn no_source_holds_what_cannot_be_seen() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut files = Vec::new();
    for folder in FOLDERS {
        sources(&root.join(folder), &mut files);
    }
    assert!(files.len() > 1_000, "{} files", files.len());
    let mut wrong = Vec::new();
    for file in files {
        // One that is no text is no source.
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        let at = file.strip_prefix(&root).expect("under it").display().to_string();
        wrong.extend(told(&text).into_iter().map(|(line, c)| format!("{at}:{line}: U+{:04X}", u32::from(c))));
    }
    assert!(wrong.is_empty(), "write each as an escape:\n{}", wrong.join("\n"));
}

#[test]
fn each_is_told_where_it_stands() {
    assert_eq!(
        told("let a = 1;\nlet b\u{200b} = 2;\u{2028}\n\u{feff}"),
        [(2, '\u{200b}'), (2, '\u{2028}'), (3, '\u{feff}')]
    );
    // What shows, and what an escape says, are read.
    assert_eq!(told("\t\u{a0}\u{2009}\u{2013}\u{e9}\u{30a2}\u{1f600}\r\n\\u{200b}"), []);
}
