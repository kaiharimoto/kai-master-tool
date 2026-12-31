//! A fixture's answers written anew from what the app says now, for when the Kotlin that wrote them is gone
//! (`docs/rust/start/CLAUDE.md`, "The kept answers"). `NEUE_ANSWERS_WRITE=1` writes them where they are kept, and refuses while
//! Kotlin can still write them, which it does until the switch (`fixtures/SWITCHED`); `NEUE_ANSWERS_INTO=<folder>` writes the same file there, which is how it is tried.
//!
//! Every run holds the writer of a conversation: where nothing differs, what it would write is what is kept, byte for byte. A picture
//! is written only where its test says it differs, so where none does nothing is written. Kotlin's own cannot come out of here
//! byte for byte: its Skia is another. `NEUE_ANSWERS_ALL=1` writes every picture all the same, into a folder, and
//! `NEUE_ANSWERS_FROM=<folder>` holds the app to the ones written there.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use neue_specimen::picture::{Picture, distance};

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

/// What stands beside the Rust app's own picture `file` that no words are kept of, since the picture cannot say whose it is.
fn mark(file: &Path) -> PathBuf {
    file.with_extension("written")
}

/// Whether the picture kept at `stem` was written by the Rust app, and is held to it with nothing allowed for Kotlin's.
pub fn own(stem: &Path) -> bool {
    let [png, words] = beside(stem);
    let ours = |file: &Path| std::fs::read_to_string(kept(file)).is_ok_and(|said| said.starts_with(OURS));
    ours(&words) || ours(&mark(&png))
}

/// The most a point may be off the Rust app's own picture, in levels: one build draws the same bytes each time, and another
/// computer's may round a colour apart.
const NEAR: u8 = 4;

/// Where `ours` is not the picture the Rust app wrote, within `area` and outside `asides`; nothing where it is.
pub fn redrawn(theirs: &Picture, ours: &Picture, area: [i32; 4], asides: &[[i32; 4]]) -> Option<String> {
    let (was, is) = ((theirs.width(), theirs.height()), (ours.width(), ours.height()));
    if was != is {
        return Some(format!("{is:?} for the {was:?} that is kept"));
    }
    let aside = |x: i32, y: i32| asides.iter().any(|a| a[0] <= x && x < a[2] && a[1] <= y && y < a[3]);
    let (mut count, mut most, mut b) = (0_u32, 0, [i32::MAX, i32::MAX, 0, 0]);
    for (x, y) in (area[1]..area[3]).flat_map(|y| (area[0]..area[2]).map(move |x| (x, y))) {
        let off = distance(theirs.rgb(x as u32, y as u32), ours.rgb(x as u32, y as u32));
        if off > NEAR && !aside(x, y) {
            count += 1;
            most = most.max(off);
            b = [b[0].min(x), b[1].min(y), b[2].max(x + 1), b[3].max(y + 1)];
        }
    }
    (count > 0).then(|| format!("{count} points are not as the app drew them, by up to {most} levels, within {b:?}"))
}

/// [`redrawn`] over the whole picture.
pub fn redrawn_whole(theirs: &Picture, ours: &Picture) -> Option<String> {
    redrawn(theirs, ours, [0, 0, theirs.width() as i32, theirs.height() as i32], &[])
}

/// The test of `:neue`'s own that `name` is.
pub fn kotlin_s(name: &str) -> PathBuf {
    repository().join("app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue").join(name)
}

/// Writes the picture `file`, which no words are kept of, where answers are written and it `differs`; whether answers are written.
pub fn alone(file: &Path, differs: bool, drawn: &Picture) -> bool {
    if writing() && (differs || asked("NEUE_ANSWERS_ALL").is_some()) {
        let kotlin = repository().join("app/studio/src");
        write(&tidy(file), &kotlin, &drawn.encode().expect("a PNG"));
        write(&tidy(&mark(file)), &kotlin, format!("{OURS}\n").as_bytes());
    }
    writing()
}

/// The words read on a picture as the Rust app keeps them.
pub fn said(reads: &[Read]) -> String {
    let mut said = format!("{OURS}\n");
    for (property, words, bounds) in reads {
        let words = if property == "EditableText" { words.clone() } else { format!("[{words}]") };
        let bounds = bounds.map(|v| v as f64 / 1_000.0);
        let node = serde_json::json!({ "bounds": bounds, "props": { property: words } });
        writeln!(said, "{node}").expect("written");
    }
    said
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
    let [png, words] = beside(stem);
    write(&tidy(&png), &kotlin, &drawn().encode().expect("a PNG"));
    write(&tidy(&words), &kotlin, said(reads).as_bytes())
}

/// `path` without its `..`.
pub fn tidy(path: &Path) -> PathBuf {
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

/// Whether `file` is, or would be made, in the repository, its links and `..` followed. One that cannot be told is taken to be.
fn within_repository(file: &Path) -> bool {
    let whole = std::path::absolute(file).expect("a path");
    let there = whole.ancestors().find(|part| part.symlink_metadata().is_ok()).expect("the root");
    let missing = whole.strip_prefix(there).expect("beneath it");
    let climbs = missing.components().any(|part| part == std::path::Component::ParentDir);
    let home = repository().canonicalize().expect("the repository");
    climbs || there.canonicalize().map_or(true, |there| there.starts_with(home))
}

#[test]
fn a_try_never_writes_in_the_repository() {
    let file = |into: &Path| within_repository(&into.join("fixtures/tools/decks.json"));
    let (home, away) = (repository(), tempfile::tempdir().expect("a folder"));
    assert!(file(&home), "itself");
    assert!(file(&home.join("no such folder")), "one that would be made in it");
    assert!(file(&home.join("rust/../docs/..")), "by a way round");
    // Windows takes a way round by its letters alone, so it can be told there.
    assert!(cfg!(windows) || file(&away.path().join("no such folder/..")), "one that cannot be told");
    assert!(!file(away.path()));
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&home, away.path().join("link")).expect("a link");
        assert!(file(&away.path().join("link")), "by a link");
        std::os::unix::fs::symlink(home.join("fixtures"), away.path().join("fixtures")).expect("a link");
        assert!(file(away.path()), "by a link within it");
    }
}

#[test]
fn a_mark_on_our_own_picture_is_noticed() {
    let plain = Picture::new(200, 200, vec![255; 200 * 200 * 4]).expect("a picture");
    let (mut near, mut marked) = (plain.clone(), plain.clone());
    near.set_rgb(20, 20, [251, 255, 255]);
    marked.set_rgb(20, 20, [250, 255, 255]);
    assert_eq!(redrawn_whole(&plain, &near), None);
    assert!(redrawn_whole(&plain, &marked).is_some());
    assert_eq!(redrawn(&plain, &marked, [0, 0, 200, 200], &[[20, 20, 21, 21]]), None, "set aside");
}

/// Whether the Rust app writes what `kotlin` wrote: it is gone, or stands there for the way back alone since the switch, whose mark
/// `switched` is.
fn ours_to_write(kotlin: &Path, switched: &Path) -> bool {
    switched.exists() || !kotlin.exists()
}

#[test]
fn from_the_switch_on_the_answers_are_ours_to_write_with_kotlin_still_there() {
    let folder = tempfile::tempdir().expect("a folder");
    let (kotlin, mark) = (folder.path().join("app"), folder.path().join("SWITCHED"));
    assert!(ours_to_write(&kotlin, &mark), "gone");
    std::fs::create_dir(&kotlin).expect("made");
    assert!(!ours_to_write(&kotlin, &mark), "it writes them still");
    std::fs::write(&mark, "").expect("written");
    assert!(ours_to_write(&kotlin, &mark), "it stands for the way back");
}

/// `now` as `file`, where it is asked for; whether it was. `kotlin` is what writes the file while it is there.
pub fn write(file: &Path, kotlin: &Path, now: &[u8]) -> bool {
    let to = match asked("NEUE_ANSWERS_INTO") {
        Some(into) => {
            let own = file.strip_prefix(repository()).expect("a file of the repository");
            let to = Path::new(&into).join(own);
            assert!(
                !within_repository(&to),
                "NEUE_ANSWERS_INTO={into} is in the repository, whose answers are kept: name one outside it"
            );
            to
        }
        None if asked("NEUE_ANSWERS_WRITE").is_some() => {
            assert!(
                ours_to_write(kotlin, &repository().join("fixtures/SWITCHED")),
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
