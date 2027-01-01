//! What an app that was ended left half written beside a file's place, by its name: this app's, and those of the Kotlin app whose folder
//! this may be (B1375). Nobody reads one back, and each may hold a person's words, so they go when they are old, and at once with the file
//! they were to be. That is for whoever holds the folder ([`crate::lock`]): no other app is at work in it then.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use crate::{DataRoot, Refusal};

/// Whose a half is, by its name alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Half<'a> {
    /// `x.json.writing-<process>-<n>.tmp`, this app's, and `.x.json.<eight>.ahead.tmp`, Kotlin's sync's and restore's (`WholeBatch`):
    /// written before their turn, they are nobody's once the app was ended.
    Ahead(&'a str),
    /// `.x.json.tmp`, Kotlin's (`File.writeWhole`): the newest a person wrote, it may be, where `x.json` is not there (B1082).
    Whole(&'a str),
    /// `x.json.tmp`, an older Kotlin's; and what a person may have called so.
    Plain(&'a str),
    /// `.guide-<n>.tmp`, `.pack-<n>.tmp` and `pending-<n>.tmp`, Kotlin's (`createTempFile`): of a file that they do not name.
    Nameless,
}

/// What `name` is a half of; none where it is a file of its own, or one this very process may be writing.
fn half(name: &str) -> Option<Half<'_>> {
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    let stem = name.strip_suffix(".tmp")?;
    if let Some((own, whose)) = stem.rsplit_once(".writing-") {
        let (process, n) = whose.split_once('-')?;
        let ended = digits(process) && digits(n) && process != std::process::id().to_string();
        return (ended && !own.is_empty()).then_some(Half::Ahead(own));
    }
    if [".guide-", ".pack-", "pending-"].iter().any(|of| stem.strip_prefix(of).is_some_and(digits)) {
        return Some(Half::Nameless);
    }
    let Some(dotted) = stem.strip_prefix('.') else {
        return Path::new(stem).extension().map(|_| Half::Plain(stem));
    };
    if let Some((own, word)) = dotted.strip_suffix(".ahead").and_then(|rest| rest.rsplit_once('.')) {
        let one = word.len() == 8 && word.bytes().all(|b| b.is_ascii_hexdigit());
        return (one && !own.is_empty()).then_some(Half::Ahead(own));
    }
    Path::new(dotted).extension().map(|_| Half::Whole(dotted))
}

/// The path of the file that the half at `path` was to be; `path` itself where it is none, or does not say.
#[must_use]
pub fn own(path: &str) -> String {
    let (folder, name) = path.rsplit_once('/').map_or(("", path), |(folder, name)| (folder, name));
    match half(name) {
        Some(Half::Ahead(own) | Half::Whole(own) | Half::Plain(own)) if folder.is_empty() => own.to_string(),
        Some(Half::Ahead(own) | Half::Whole(own) | Half::Plain(own)) => format!("{folder}/{own}"),
        _ => path.to_string(),
    }
}

/// The halves of the folders that something was deleted from, as each was first looked at: who holds the data folder makes no new one.
#[derive(Debug, Clone, Default)]
pub(crate) struct Seen(Arc<Mutex<HashMap<PathBuf, Vec<String>>>>);

/// The names of the files in `folder` itself, no link among them.
fn files(folder: &Path) -> impl Iterator<Item = String> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries.filter(|e| e.file_type().is_ok_and(|kind| kind.is_file())).filter_map(|e| e.file_name().into_string().ok())
}

impl Seen {
    /// The halves of the file at `path` taken away, and those beside it that say of no file.
    pub(crate) fn go_with(&self, path: &Path) {
        let (Some(folder), Some(name)) = (path.parent(), path.file_name().and_then(|name| name.to_str())) else {
            return;
        };
        let mut seen = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let here = seen
            .entry(folder.to_path_buf())
            .or_insert_with(|| files(folder).filter(|name| half(name).is_some()).collect());
        here.retain(|one| {
            let goes = match half(one) {
                Some(Half::Ahead(own) | Half::Whole(own) | Half::Plain(own)) => own == name,
                Some(Half::Nameless) => true,
                None => false,
            };
            !goes || fs::remove_file(folder.join(one)).is_err()
        });
    }
}

impl DataRoot {
    /// Every file below `folder` as [`DataRoot::files`] tells them, and the halves too: for what is deleted whole.
    ///
    /// # Errors
    ///
    /// As [`DataRoot::files`]'s.
    pub fn files_and_halves(&self, folder: &str) -> Result<Vec<String>, Refusal> {
        let mut all = self.files(folder)?;
        self.folders(folder, true, &mut |at, names| {
            all.extend(names.iter().filter(|name| half(name).is_some()).map(|name| format!("{at}/{name}")));
        });
        Ok(all)
    }

    /// The halves in `folder`, and below it where that is `deep`, that are older than `age` taken away, for who holds the data folder. One
    /// that may be the only words there are stays, as does one that a person may have named so. How many went.
    pub fn clear_halves(&self, folder: &str, deep: bool, age: Duration) -> usize {
        let mut went = 0;
        if self.line_stands().is_err() {
            return went;
        }
        let now = SystemTime::now();
        self.folders(folder, deep, &mut |at, names| {
            let Ok(folder) = self.inside(at) else { return };
            let there: HashSet<&str> = names.iter().map(String::as_str).collect();
            for name in names {
                let goes = match half(name) {
                    Some(Half::Ahead(_) | Half::Nameless) => true,
                    // A backup is whole only under its own name.
                    Some(Half::Whole(own)) => there.contains(own) || own.ends_with(".nmtbackup"),
                    Some(Half::Plain(_)) | None => false,
                };
                let path = folder.join(name);
                let old = || {
                    let at = fs::symlink_metadata(&path).and_then(|meta| meta.modified()).ok()?;
                    now.duration_since(at).ok()
                };
                if goes && old().is_some_and(|old| old > age) && fs::remove_file(&path).is_ok() {
                    went += 1;
                }
            }
        });
        went
    }

    /// `each` told of `folder`, and of those below it where that is `deep`, with the names of the files in it. No link is followed, and no
    /// folder looked into whose name begins with a point.
    fn folders(&self, folder: &str, deep: bool, each: &mut dyn FnMut(&str, &[String])) {
        let mut left = vec![folder.to_string()];
        while let Some(at) = left.pop() {
            let Ok(path) = self.inside(&at) else { continue };
            if !fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_dir()) {
                continue;
            }
            if deep {
                let below = fs::read_dir(&path).into_iter().flatten().flatten();
                let below = below.filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()));
                let below = below.filter_map(|entry| entry.file_name().into_string().ok());
                left.extend(below.filter(|name| !name.starts_with('.')).map(|name| format!("{at}/{name}")));
            }
            each(&at, &files(&path).collect::<Vec<_>>());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A_DAY: Duration = Duration::from_hours(24);

    /// A folder with `ai/decks/a.md` and `ai/decks/b.md`, and beside them `names`, written two days ago.
    fn scene(names: &[&str]) -> crate::Scratch {
        let scratch = DataRoot::scratch().expect("a scratch folder");
        let root = scratch.root();
        root.create_dir("ai/decks").expect("a folder");
        for name in ["a.md", "b.md"].iter().chain(names) {
            put(root, name, 2);
        }
        scratch
    }

    fn put(root: &DataRoot, name: &str, days: u32) {
        let at = root.file_path("ai/decks").expect("inside").join(name);
        fs::write(&at, "words").expect("written");
        let file = fs::File::options().write(true).open(&at).expect("open");
        file.set_modified(SystemTime::now() - A_DAY * days).expect("its time");
    }

    fn left(root: &DataRoot) -> Vec<String> {
        let mut left: Vec<String> = files(&root.file_path("ai/decks").expect("inside")).collect();
        left.sort();
        left
    }

    /// Each way either app names a half, of `a.md`.
    fn halves() -> [String; 5] {
        [".a.md.0a1b2c3d.ahead.tmp", ".a.md.tmp", ".guide-184467.tmp", "a.md.writing-1-2.tmp", "pending-12.tmp"]
            .map(String::from)
    }

    /// What is nobody's half, though it ends as one.
    const KEPT: [&str; 9] = [
        ".a.md.by hand.ahead.tmp",
        ".guide-mine.tmp",
        ".notes.tmp",
        "a.md.writing-by hand.tmp",
        "b.md.tmp",
        "my list.tmp",
        "pending-review.tmp",
        "tmp",
        "x.tmp.md",
    ];

    #[test]
    fn old_halves_go_and_a_persons_own_files_stay() {
        let halves = halves();
        for one in &halves {
            let scene = scene(&[&[one.as_str()], &KEPT[..]].concat());
            let before = left(scene.root());
            assert_eq!(scene.root().clear_halves("ai", true, A_DAY), 1, "{one}");
            let after = left(scene.root());
            assert_eq!(before.iter().filter(|name| !after.contains(name)).collect::<Vec<_>>(), [one], "{one} alone");
        }
    }

    #[test]
    fn a_young_half_stays_and_so_does_one_of_this_very_app() {
        let scene = scene(&[]);
        let own = format!("a.md.writing-{}-3.tmp", std::process::id());
        for name in halves() {
            put(scene.root(), &name, 0);
        }
        put(scene.root(), &own, 9);
        let before = left(scene.root());
        assert_eq!(scene.root().clear_halves("ai", true, A_DAY), 0);
        scene.root().remove_file("ai/decks/a.md").expect("deleted");
        assert_eq!(before.len(), 8);
        assert_eq!(left(scene.root()), [own, "b.md".to_string()]);
    }

    /// B1082: with no file beside it, it may be all there is of what was written last. A backup's is never that.
    #[test]
    fn the_only_words_there_are_stay_until_they_are_forgotten() {
        let scene = scene(&[".gone.md.tmp", ".made.nmtbackup.tmp"]);
        let root = scene.root();
        assert_eq!(root.clear_halves("ai", true, A_DAY), 1);
        assert_eq!(left(root), [".gone.md.tmp", "a.md", "b.md"]);
        assert!(root.remove_file("ai/decks/gone.md").is_err(), "it is not there");
        assert_eq!(left(root), ["a.md", "b.md"]);
    }

    #[test]
    fn a_file_deleted_takes_its_own_halves_with_it_at_once() {
        let halves = halves();
        let young: Vec<&str> = halves.iter().map(String::as_str).chain(["a.md.tmp"]).collect();
        let scene = scene(&[]);
        for name in young.iter().chain(&[".b.md.tmp", ".b.md.0a1b2c3d.ahead.tmp"]).chain(&KEPT) {
            put(scene.root(), name, 0);
        }
        scene.root().remove_file("ai/decks/a.md").expect("deleted");
        let mut kept: Vec<&str> = [".b.md.0a1b2c3d.ahead.tmp", ".b.md.tmp", "b.md"].into_iter().chain(KEPT).collect();
        kept.sort_unstable();
        assert_eq!(left(scene.root()), kept);
    }

    #[test]
    fn what_is_deleted_whole_is_told_with_its_halves() {
        let scene = scene(&[".gone.md.tmp", "my list.tmp"]);
        let mut all = scene.root().files_and_halves("ai").expect("listed");
        all.sort();
        assert_eq!(all, ["ai/decks/.gone.md.tmp", "ai/decks/a.md", "ai/decks/b.md"]);
        assert_eq!(own("ai/decks/.gone.md.tmp"), "ai/decks/gone.md");
        assert_eq!(own("ai/decks/a.md"), "ai/decks/a.md");
    }

    /// The folder itself alone where it is not `deep`: a kept copy of the data stays as it was made.
    #[test]
    fn what_lies_deeper_stays_where_only_the_folder_itself_is_asked() {
        let scene = scene(&[".a.md.tmp"]);
        assert_eq!(scene.root().clear_halves("ai", false, A_DAY), 0);
        assert_eq!(scene.root().clear_halves("ai/decks", false, A_DAY), 1);
    }
}
