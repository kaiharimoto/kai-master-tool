//! Many files written whole, one after another, which a slow disk has no time for (`WholeBatch`, `WholeFiles.kt`): each is on the disk
//! before it takes the other's place, and waiting for that a file at a time a restore of a thousand took minutes. The next ones are written
//! beside their places, [`AT_ONCE`] of them waited for at once, and each is put in its place in its turn. The folders they were given
//! their names in are waited for once, at the end of each such part, and nothing is said of a file before that.

use std::collections::{BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::{DataRoot, Refusal};

/// So many files are waited for at once: a phone's memory card does no more with more.
pub const AT_ONCE: usize = 4;

/// So many are written ahead, and no more bytes than [`BYTES`], which are held in memory and lie on the disk twice.
pub const FILES: usize = 64;
const BYTES: usize = 16 * 1024 * 1024;

/// How many of the first of `lengths` are written ahead together: one at least.
#[must_use]
pub fn next(lengths: impl IntoIterator<Item = usize>) -> usize {
    let mut bytes = 0_usize;
    let fits = |length: &usize| {
        bytes = bytes.saturating_add(*length);
        bytes <= BYTES
    };
    lengths.into_iter().take(FILES).take_while(fits).count().max(1)
}

/// `does` for each of `all`, by [`AT_ONCE`] threads.
fn each<T: Sync>(all: &[T], does: impl Fn(&T) + Sync) {
    let next = AtomicUsize::new(0);
    #[cfg(any(test, feature = "testing"))]
    let as_asked = crate::waits_for_none();
    std::thread::scope(|scope| {
        for _ in 0..AT_ONCE.min(all.len()) {
            scope.spawn(|| {
                #[cfg(any(test, feature = "testing"))]
                let _as_asked = as_asked.then(crate::not_waiting);
                while let Some(one) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                    does(one);
                }
            });
        }
    });
}

/// The disk waited for, for what is at `path`: a test looks on.
fn waited(path: &Path, waits: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
    #[cfg(test)]
    let _here = tests::Wait::began(path);
    #[cfg(not(test))]
    let _ = path;
    waits()
}

/// `bytes` in a new file at `beside`, on the disk. What went wrong leaves nothing there.
///
/// # Errors
///
/// The system's.
pub fn written(beside: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::options().write(true).create_new(true).open(beside)?;
    let done = file.write_all(bytes).and_then(|()| waited(beside, || crate::settled(&file)));
    drop(file);
    done.inspect_err(|_| drop(fs::remove_file(beside)))
}

/// Files that lie whole beside their places, by those, and the folders that gave names since they were last waited for.
#[derive(Debug, Default)]
pub struct Ahead {
    ready: HashMap<PathBuf, (PathBuf, Vec<u8>)>,
    folders: BTreeSet<PathBuf>,
}

impl Ahead {
    /// `files` written: where each is to be, where it lies until then, and what it holds. One that could not be is passed over: whoever
    /// puts it in its place meets what is wrong. What was not put of the last ones is taken away.
    pub fn write(&mut self, files: Vec<(PathBuf, PathBuf, Vec<u8>)>) {
        self.clear();
        let ready = Mutex::new(Vec::new());
        each(&files, |(place, beside, bytes)| {
            if written(beside, bytes).is_ok() {
                ready.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(place.clone());
            }
        });
        let ready: BTreeSet<PathBuf> =
            ready.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner).into_iter().collect();
        for (place, beside, bytes) in files {
            if ready.contains(&place) {
                self.ready.insert(place, (beside, bytes));
            }
        }
    }

    /// The file that lies beside `place` with `bytes` in it, which is the caller's now; none where there is no such one.
    pub fn take(&mut self, place: &Path, bytes: &[u8]) -> Option<PathBuf> {
        let (beside, held) = self.ready.remove(place)?;
        if held == bytes {
            return Some(beside);
        }
        let _ = fs::remove_file(beside);
        None
    }

    /// `place` has its name: its folder is waited for by [`Ahead::settle`].
    pub fn named(&mut self, place: &Path) {
        self.folders.extend(place.parent().map(Path::to_path_buf));
    }

    /// The folders that gave names waited for, where a system lets a folder be. One that cannot be waited for stops nothing, as it never did.
    pub fn settle(&mut self) {
        let folders: Vec<PathBuf> = std::mem::take(&mut self.folders).into_iter().collect();
        #[cfg(unix)]
        each(&folders, |folder| drop(waited(folder, || crate::folder_settled(folder))));
        #[cfg(not(unix))]
        drop(folders);
    }

    /// What was written and not put in its place taken away.
    pub fn clear(&mut self) {
        for (_, (beside, _)) in self.ready.drain() {
            let _ = fs::remove_file(beside);
        }
    }
}

impl Drop for Ahead {
    fn drop(&mut self) {
        self.settle();
        self.clear();
    }
}

/// [`Ahead`] for a data folder's files.
#[derive(Debug)]
pub struct Together {
    root: DataRoot,
    ahead: Ahead,
}

impl Together {
    /// Of the files in `root`.
    #[must_use]
    pub fn new(root: &DataRoot) -> Self {
        Self { root: root.clone(), ahead: Ahead::default() }
    }

    /// `files` written beside their places, their folders made. What the wall refuses is passed over: [`Together::write_if`] says it.
    /// So is one that differs from another of them in capitals alone, by its name or a folder's: a disk may have one place for both.
    pub fn ahead<'a>(&mut self, files: impl IntoIterator<Item = (&'a str, Vec<u8>)>) {
        let mut spelt: HashMap<String, &'a str> = HashMap::new();
        let one = |(relative, bytes): (&'a str, Vec<u8>)| {
            let ends = relative.match_indices('/').map(|(at, _)| at).chain([relative.len()]);
            for part in ends.map(|end| &relative[..end]) {
                if *spelt.entry(part.to_lowercase()).or_insert(part) != part {
                    return None;
                }
            }
            if let Some((folder, _)) = relative.rsplit_once('/') {
                self.root.create_dir(folder).ok()?;
            }
            Some((self.root.inside(relative).ok()?, self.root.inside(&crate::beside(relative)).ok()?, bytes))
        };
        let files = files.into_iter().filter_map(one).collect();
        self.ahead.write(files);
    }

    /// [`DataRoot::write_if`], but that the file's folder is not waited for before [`Together::settle`].
    ///
    /// # Errors
    ///
    /// The same.
    pub fn write_if(&mut self, relative: &str, bytes: &[u8], stands: impl FnOnce() -> bool) -> Result<bool, Refusal> {
        let place = self.root.inside(relative)?;
        let put = match self.ahead.take(&place, bytes) {
            Some(beside) => self.root.put_at(relative, &beside, &place, stands)?,
            None => self.root.written_as(relative, bytes, crate::FORCED, stands)?.is_some(),
        };
        if put {
            self.ahead.named(&place);
        }
        Ok(put)
    }

    /// [`DataRoot::write`] in the same way.
    ///
    /// # Errors
    ///
    /// The same.
    pub fn write(&mut self, relative: &str, bytes: &[u8]) -> Result<(), Refusal> {
        self.write_if(relative, bytes, || true).map(drop)
    }

    /// Whether a file was put in its place whose folder is still to be waited for: nothing may tell of it yet.
    #[must_use]
    pub fn owes(&self) -> bool {
        !self.ahead.folders.is_empty()
    }

    /// Every file put in its place so far has its name on the disk: what tells of them may be written.
    pub fn settle(&mut self) {
        self.ahead.settle();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::MutexGuard;

    use super::*;

    /// Every wait of these tests: what for, and how many went on at once as it began.
    static WAITS: Mutex<(usize, Vec<(PathBuf, usize)>)> = Mutex::new((0, Vec::new()));
    /// One test at a time, or they would count each other's.
    static TURN: Mutex<()> = Mutex::new(());

    fn waits() -> MutexGuard<'static, (usize, Vec<(PathBuf, usize)>)> {
        WAITS.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(super) struct Wait;

    impl Wait {
        pub(super) fn began(path: &Path) -> Self {
            {
                let mut all = waits();
                all.0 += 1;
                let now = all.0;
                all.1.push((path.to_path_buf(), now));
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
            Self
        }
    }

    impl Drop for Wait {
        fn drop(&mut self) {
            waits().0 -= 1;
        }
    }

    fn scene() -> (MutexGuard<'static, ()>, tempfile::TempDir, DataRoot) {
        let turn = TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        waits().1.clear();
        let scratch = tempfile::tempdir().expect("a scratch folder");
        let root = DataRoot::open_at(&scratch.path().join("data")).expect("a data folder");
        (turn, scratch, root)
    }

    /// Everything in `folder`, the half written too.
    fn all(root: &DataRoot, folder: &str) -> Vec<String> {
        let at = fs::read_dir(root.file_path(folder).expect("inside")).expect("listed");
        let mut out: Vec<String> =
            at.map(|one| one.expect("listed").file_name().to_string_lossy().into_owned()).collect();
        out.sort();
        out
    }

    #[test]
    fn files_are_waited_for_four_at_once_before_any_has_its_place_and_their_folders_once() {
        let (_turn, _scratch, root) = scene();
        let files: Vec<(String, Vec<u8>)> = (0..20)
            .map(|n| (format!("{}/{n}.md", if n % 2 == 0 { "ai" } else { "duel" }), vec![b'a'; n + 1]))
            .collect();
        root.create_dir("ai").expect("a folder");
        root.write("ai/0.md", b"as it was").expect("written");
        let mut together = Together::new(&root);
        together.ahead(files.iter().map(|(at, bytes)| (at.as_str(), bytes.clone())));
        let waited: Vec<(PathBuf, usize)> = waits().1.clone();
        assert_eq!(waited.len(), 20);
        assert_eq!(waited.iter().map(|(_, at_once)| *at_once).max(), Some(AT_ONCE), "four at once");
        assert_eq!(root.read("ai/0.md").expect("there"), b"as it was", "nothing is in its place yet");
        assert!(root.read("duel/1.md").is_err());
        for (at, bytes) in &files {
            together.write(at, bytes).expect("written");
            assert_eq!(&root.read(at).expect("there"), bytes);
        }
        assert_eq!(waits().1.len(), 20, "and none is waited for again");
        assert!(together.owes());
        together.settle();
        assert!(!together.owes());
        let folders: Vec<PathBuf> = waits().1[20..].iter().map(|(path, _)| path.clone()).collect();
        assert_eq!(folders.len(), if cfg!(unix) { 2 } else { 0 });
        together.settle();
        assert_eq!(waits().1.len(), 20 + folders.len(), "each folder once");
        assert_eq!((all(&root, "ai").len(), all(&root, "duel").len()), (10, 10), "nothing is left beside them");
    }

    #[test]
    fn what_is_not_put_in_its_place_is_taken_away_and_what_changed_is_written_as_it_is() {
        let (_turn, _scratch, root) = scene();
        let mut together = Together::new(&root);
        together.ahead([("ai/a.md", b"one".to_vec()), ("ai/b.md", b"two".to_vec()), ("ai/c.md", b"three".to_vec())]);
        assert_eq!(all(&root, "ai").len(), 3);
        together.write("ai/a.md", b"another").expect("written");
        assert_eq!(root.read("ai/a.md").expect("there"), b"another");
        assert!(!together.write_if("ai/b.md", b"two", || false).expect("not refused"), "it no longer stands");
        assert_eq!(all(&root, "ai").len(), 2, "one in its place, one beside its own");
        // A file that could not be written ahead says why as it is put.
        root.create_dir("ai/d.md/within").expect("a folder of its name");
        assert!(together.write("ai/d.md", b"four").is_err());
        drop(together);
        assert_eq!(all(&root, "ai"), ["a.md", "d.md"]);
    }

    #[test]
    fn of_two_that_differ_in_capitals_alone_one_is_written_ahead() {
        let (_turn, _scratch, root) = scene();
        let mut together = Together::new(&root);
        let all = ["Notes/a.md", "notes/b.md", "Notes/A.md", "Notes/c.md"];
        together.ahead(all.map(|at| (at, at.as_bytes().to_vec())));
        assert_eq!(waits().1.len(), 2);
        assert!(!root.file_path("notes").expect("inside").exists() || !cfg!(target_os = "linux"));
    }

    /// An app ended by force leaves what it had written ahead: it goes as the folder is next read, and this one's own stays.
    #[test]
    fn what_an_app_that_was_ended_left_is_taken_away() {
        let (_turn, _scratch, root) = scene();
        let mut together = Together::new(&root);
        together.ahead([("ai/a.md", b"one".to_vec())]);
        let another = std::process::id() + 1;
        let left = format!("b.md.writing-{another}-3.tmp");
        for name in [left.as_str(), "c.md.writing-by hand.tmp", "d.writing-1-2.md"] {
            fs::write(root.file_path("ai").expect("inside").join(name), b"half").expect("left");
        }
        assert!(root.files("ai").expect("listed").is_empty());
        let there = all(&root, "ai");
        assert_eq!(there.len(), 3, "{there:?}");
        assert!(!there.contains(&left));
        together.write("ai/a.md", b"one").expect("written");
        assert_eq!(root.files("ai").expect("listed"), ["ai/a.md"]);
    }

    #[test]
    fn so_many_are_written_ahead_and_no_more_bytes_than_there_is_room_for() {
        assert_eq!(next(vec![1; 200]), FILES);
        assert_eq!(next([BYTES, 1, 1]), 1);
        assert_eq!(next([BYTES * 2, 1]), 1, "one at least");
        assert_eq!(next([BYTES / 2, BYTES / 2, 1]), 2);
    }
}
