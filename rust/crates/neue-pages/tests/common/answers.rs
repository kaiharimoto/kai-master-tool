//! A fixture's answers written anew from what the app says now, for when the Kotlin that wrote them is gone
//! (`docs/rust/start/CLAUDE.md`, "The kept answers"). `NEUE_ANSWERS_WRITE=1` writes them where they are kept, and refuses while
//! Kotlin can still write them; `NEUE_ANSWERS_INTO=<folder>` writes the same file there, which is how it is tried.
//!
//! Every run holds the writer of a conversation: where nothing differs, what it would write is what is kept, byte for byte. A picture
//! is written only where its test says it differs, so where none does nothing is written. Kotlin's own cannot come out of here
//! byte for byte: its Skia is another. `NEUE_ANSWERS_ALL=1` writes every picture all the same, into a folder, and
//! `NEUE_ANSWERS_FROM=<folder>` holds the app to the ones written there.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use neue_specimen::picture::Picture;

/// A thing read of a box, as `common::Read` is.
type Read = (String, String, [i64; 4]);

/// The repository's own folder.
pub fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(3).expect("the repository").to_path_buf()
}

/// The lines of a file that are answers, each written anew in its turn.
pub struct Answers {
    file: PathBuf,
    kotlin: PathBuf,
    whole: String,
    lines: Vec<String>,
    /// The places of the calls among the lines.
    calls: Vec<usize>,
    at: usize,
}

impl Answers {
    /// Of `file`, which holds `whole` and is written by `kotlin` (under `app/`) while that is there.
    pub fn of(file: &Path, whole: &str, kotlin: &str) -> Self {
        let lines: Vec<String> = whole.split('\n').map(String::from).collect();
        let calls = (0..lines.len()).filter(|at| lines[*at].starts_with("{\"tool\":")).collect();
        let kotlin = repository().join("app").join(kotlin);
        Self { file: file.into(), kotlin, whole: whole.into(), lines, calls, at: 0 }
    }

    /// The next call's line as it is kept.
    pub fn next(&self) -> &str {
        &self.lines[self.calls[self.at]]
    }

    /// The next call stays as it is.
    pub fn skip(&mut self) {
        self.at += 1;
    }

    /// The next call's line, as it is said now.
    pub fn line(&mut self, now: &str) {
        let kept = &mut self.lines[self.calls[self.at]];
        let comma = if kept.ends_with(',') { "," } else { "" };
        *kept = format!("{now}{comma}");
        self.at += 1;
    }

    /// Writes the file when it is asked for; whether it was.
    pub fn written(&self) -> bool {
        let now = self.lines.join("\n");
        write(&self.file, &self.kotlin, now.as_bytes())
    }

    /// That the writer writes what is kept, where the app says what is kept.
    pub fn same_bytes(&self) {
        let kept = self.whole.split('\n');
        let other = kept.zip(&self.lines).find(|(was, now)| was != now);
        assert_eq!(other.map(|(was, now)| (was, now.as_str())), None, "written otherwise than it is kept");
    }
}

fn asked(what: &str) -> Option<String> {
    std::env::var(what).ok().filter(|said| !said.is_empty())
}

/// Whether answers are being written.
pub fn writing() -> bool {
    asked("NEUE_ANSWERS_INTO").is_some() || asked("NEUE_ANSWERS_WRITE").is_some()
}

/// `file` of the fixtures, or the one written in its place in the folder that is tried.
pub fn kept(file: &Path) -> PathBuf {
    let Some(from) = asked("NEUE_ANSWERS_FROM") else { return file.into() };
    let own = tidy(file);
    let tried = own.strip_prefix(repository()).map(|own| Path::new(&from).join(own));
    tried.ok().filter(|tried| tried.exists()).unwrap_or_else(|| file.into())
}

/// The first line of what a picture of the Rust app's own says: Kotlin's have a node there.
const OURS: &str = "{\"written\":\"by the Rust app\"}";

/// Whether a line of a semantics file is of no node.
pub fn heads(line: &str) -> bool {
    line == OURS
}

/// The picture `<stem>.png` and the words on it beside it.
fn beside(stem: &Path) -> [PathBuf; 2] {
    let name = stem.file_name().and_then(|name| name.to_str()).expect("a name");
    [".png", ".semantics.jsonl"].map(|end| stem.with_file_name(format!("{name}{end}")))
}

/// Whether the picture kept at `stem` was written by the Rust app, and is held to it with nothing allowed for Kotlin's.
pub fn own(stem: &Path) -> bool {
    std::fs::read_to_string(kept(&beside(stem)[1])).is_ok_and(|said| said.starts_with(OURS))
}

/// Writes the picture `file`, which no words are kept of, where answers are written and it `differs`; whether answers are written.
pub fn alone(file: &Path, differs: bool, drawn: &Picture) -> bool {
    if writing() && (differs || asked("NEUE_ANSWERS_ALL").is_some()) {
        write(&tidy(file), &repository().join("app/studio/src"), &drawn.encode().expect("a PNG"));
    }
    writing()
}

/// Writes the picture `stem` and what is read on it, where answers are written and it `differs`; whether answers are written.
pub fn picture(stem: &Path, differs: bool, drawn: impl FnOnce() -> Picture, reads: &[Read]) -> bool {
    if !writing() {
        return false;
    }
    if !differs && asked("NEUE_ANSWERS_ALL").is_none() {
        return true;
    }
    let kotlin = repository().join("app/studio/src");
    let mut said = format!("{OURS}\n");
    for (property, words, bounds) in reads {
        let words = if property == "EditableText" { words.clone() } else { format!("[{words}]") };
        let bounds = bounds.map(|v| v as f64 / 1_000.0);
        let node = serde_json::json!({ "bounds": bounds, "props": { property: words } });
        writeln!(said, "{node}").expect("written");
    }
    let [png, words] = beside(stem);
    write(&tidy(&png), &kotlin, &drawn().encode().expect("a PNG"));
    write(&tidy(&words), &kotlin, said.as_bytes())
}

/// `path` without its `..`.
fn tidy(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        if part == std::path::Component::ParentDir {
            out.pop();
        } else {
            out.push(part);
        }
    }
    out
}

/// `now` as `file`, where it is asked for; whether it was. `kotlin` is what writes the file while it is there.
pub fn write(file: &Path, kotlin: &Path, now: &[u8]) -> bool {
    let to = match asked("NEUE_ANSWERS_INTO") {
        Some(into) => {
            let own = file.strip_prefix(repository()).expect("a file of the repository");
            Path::new(&into).join(own)
        }
        None if asked("NEUE_ANSWERS_WRITE").is_some() => {
            assert!(
                !kotlin.exists(),
                "{} still writes {}: change it there (NEUE_ANSWERS_INTO=<folder> tries this one)",
                kotlin.display(),
                file.display()
            );
            file.into()
        }
        None => return false,
    };
    std::fs::create_dir_all(to.parent().expect("a folder")).expect("made");
    std::fs::write(&to, now).expect("written");
    true
}

/// `value` with its fields in `order`, which are all it may have.
pub fn ordered(value: &serde_json::Value, order: &[&str]) -> String {
    let Some(all) = value.as_object() else { return value.to_string() };
    let lost: Vec<&String> = all.keys().filter(|key| !order.contains(&key.as_str())).collect();
    assert!(lost.is_empty(), "{lost:?} have no place");
    let said = order.iter().filter_map(|key| Some(format!("\"{key}\":{}", all.get(*key)?)));
    format!("{{{}}}", said.collect::<Vec<_>>().join(","))
}
