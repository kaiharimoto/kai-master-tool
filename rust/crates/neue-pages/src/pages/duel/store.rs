//! Where the duel page keeps what it keeps (`DuelStore.kt`, `FileDuelStore.kt`): files under `duel/` in the app's folder, each
//! written whole beside itself and put in its place. A file that is there and cannot be read is left as it is and never
//! written over, and that is said ([`Kept::Unread`]). The duel left in play alone is set aside whole ([`Store::read_or_aside`]), since
//! no other would ever be kept while it lay there.

use std::time::{Duration, UNIX_EPOCH};

use neue_core::duel::house_rulings;
use neue_core::sync::sha256;
use neue_profile::{DataRoot, Refusal};

use super::duels::Duels;
use super::spotlight::LINES;
use crate::first_look::{self, First, Reads};
use crate::shell::App;

/// The duel in play (`Duels.CURRENT`).
pub const CURRENT: &str = "current.json";

/// The files' own folder.
const FOLDER: &str = "duel";

/// Where a file that does not read is moved to (`UnreadDocuments`).
const ASIDE: &str = "backups/unread";

/// What a file held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept<T> {
    /// It is not there.
    None,
    /// It was read.
    Read(T),
    /// It is there, and is not one this version can read.
    Unread,
}

impl<T> Kept<T> {
    /// It is there, and is not one this version can read.
    pub fn unread(&self) -> bool {
        matches!(self, Kept::Unread)
    }
}

/// What the page's three files held as its first look read them, away from the window (LATER 45).
pub(crate) struct Files {
    rulings: Kept<String>,
    lines: Kept<String>,
    left: Kept<String>,
}

impl Files {
    fn read(store: &Store) -> Self {
        let read = |name| store.read(name, |text| Some(text.to_string()));
        Files { rulings: read(house_rulings::PATH), lines: read(LINES), left: read(CURRENT) }
    }

    /// What is under `name`, made what it holds by `parse`.
    fn under<T>(&self, name: &str, parse: impl FnOnce(&str) -> Option<T>) -> Option<Kept<T>> {
        let held = match name {
            house_rulings::PATH => &self.rulings,
            LINES => &self.lines,
            CURRENT => &self.left,
            _ => return None,
        };
        Some(match held {
            Kept::Read(text) => parse(text).map_or(Kept::Unread, Kept::Read),
            Kept::None => Kept::None,
            Kept::Unread => Kept::Unread,
        })
    }
}

impl First for Files {
    const NAME: &'static str = "duel";

    fn there(app: &App) -> bool {
        app.held::<Duels>().is_some()
    }

    fn reads(app: &App) -> Option<Reads<Self>> {
        let store = Store::new(Some(app.folder.clone()?));
        Some(Box::new(move || Files::read(&store)))
    }
}

/// The page's files as they are read for it: from what its first look had by then, or from the disk.
pub(super) struct Opens(Option<Files>);

impl Opens {
    pub fn of(app: &App) -> Self {
        Opens(first_look::taken(app))
    }

    /// [`Store::read`].
    pub fn read<T>(&self, store: &Store, name: &str, parse: impl Fn(&str) -> Option<T>) -> Kept<T> {
        self.0.as_ref().and_then(|files| files.under(name, &parse)).unwrap_or_else(|| store.read(name, parse))
    }

    /// [`Store::read_or_aside`]. One that did not read is asked of the disk again, which sets it aside.
    pub fn read_or_aside<T>(&self, store: &Store, name: &str, parse: impl Fn(&str) -> Option<T>) -> (Kept<T>, bool) {
        match self.0.as_ref().and_then(|files| files.under(name, &parse)) {
            Some(held) if !held.unread() => (held, false),
            _ => store.read_or_aside(name, parse),
        }
    }
}

/// A file of a folder: its name, how long it is, and when it was last written, in milliseconds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Its name in its folder.
    pub name: String,
    /// Its bytes.
    pub length: u64,
    /// When it was written.
    pub modified: i64,
}

/// How often a file that is there is asked for before it counts as one that cannot be read (`FileToChange.TRIES`).
pub const TRIES: u32 = 3;

/// How far apart a file somebody holds is asked for (`FileToChange.TRY_AGAIN_MS`).
const TRY_AGAIN: Duration = Duration::from_millis(40);

/// The page's files; nothing is kept for a scene, which has no folder.
#[derive(Debug, Clone)]
pub struct Store {
    root: Option<DataRoot>,
    folder: &'static str,
}

/// Nothing is kept.
impl Default for Store {
    fn default() -> Self {
        Store::new(None)
    }
}

/// `isFileOfNothing(text)`: what a power cut leaves of a file, nothing at all, blanks, or the zeros a disk gives for what was
/// never written. There is nothing in it to lose, so it is as good as no file, where one that does not read is never written
/// over.
pub(crate) fn is_file_of_nothing(text: &str) -> bool {
    text.split('\0').all(neue_core::kotlin::is_blank)
}

impl Store {
    /// The files in the app's folder.
    pub fn new(root: Option<DataRoot>) -> Self {
        Store::under(root, FOLDER)
    }

    /// The files in another folder of the app's.
    pub fn under(root: Option<DataRoot>, folder: &'static str) -> Self {
        Store { root, folder }
    }

    /// The files of `folder`, another of the same app's.
    #[must_use]
    pub fn beside(&self, folder: &'static str) -> Self {
        Store::under(self.root.clone(), folder)
    }

    fn path(&self, name: &str) -> String {
        format!("{}/{name}", self.folder)
    }

    /// Whether there is surely no such file. It opens none, and so waits for nobody who holds one.
    pub fn is_none(&self, name: &str) -> bool {
        self.root.as_ref().is_none_or(|root| root.is_none(&self.path(name)))
    }

    /// `read(name)`, made what it holds by `parse`.
    pub fn read<T>(&self, name: &str, parse: impl FnOnce(&str) -> Option<T>) -> Kept<T> {
        let Some(root) = &self.root else { return Kept::None };
        let file = self.path(name);
        if root.is_none(&file) {
            return Kept::None;
        }
        let read = root.read(&file).ok().and_then(|bytes| String::from_utf8(bytes).ok());
        if read.as_deref().is_some_and(is_file_of_nothing) {
            return Kept::None;
        }
        read.and_then(|text| parse(&text)).map_or(Kept::Unread, Kept::Read)
    }

    /// The same, and one that does not read is moved whole to [`ASIDE`] and then is none: whether it was. What cannot be read just now, or
    /// cannot be kept there, is left as it is. Its name there ends as no document's of the library does, so sync goes on as it was.
    pub fn read_or_aside<T>(&self, name: &str, parse: impl Fn(&str) -> Option<T>) -> (Kept<T>, bool) {
        let held = self.read(name, &parse);
        let Some(root) = self.root.as_ref().filter(|_| held.unread()) else { return (held, false) };
        let file = self.path(name);
        let Ok(bytes) = root.read(&file) else { return (held, false) };
        // Another program may have had it a moment ago, and it reads now.
        if let Some(read) = std::str::from_utf8(&bytes).ok().and_then(parse) {
            return (Kept::Read(read), false);
        }
        let kept = format!("{ASIDE}/duel-{}.txt", &sha256::hex(&bytes)[..12]);
        let whole = || root.read(&kept).is_ok_and(|there| there == bytes);
        let moved = (whole() || (root.create_dir(ASIDE).and_then(|()| root.write(&kept, &bytes)).is_ok() && whole()))
            && root.remove_file(&file).is_ok();
        if moved { (Kept::None, true) } else { (held, false) }
    }

    /// `FileToChange.read(f, name, decode)`: what a file about to be written over holds; none where there is none, or an empty one. One that is
    /// there and does not read is never taken for that, and why is said in words. A file another program holds for a moment
    /// is asked for `tries` times, a little apart: once on the window's thread, which does not wait.
    pub fn to_change<T>(&self, name: &str, tries: u32, parse: impl Fn(&str) -> Option<T>) -> Result<Option<T>, String> {
        let Some(root) = &self.root else { return Ok(None) };
        let file = self.path(name);
        for again in 1..=tries {
            if root.is_none(&file) {
                return Ok(None);
            }
            match root.read(&file).ok().map(String::from_utf8) {
                Some(Ok(text)) if is_file_of_nothing(&text) => return Ok(None),
                Some(Ok(text)) if let Some(held) = parse(&text) => return Ok(Some(held)),
                Some(_) => {
                    return Err(crate::tools::unknown(&file));
                }
                None if again < tries => std::thread::sleep(TRY_AGAIN),
                None => {}
            }
        }
        Err(format!(
            "{file} is there but could not be read just now, so nothing was written and it is as it was. Another program may \
             be holding it: try again in a moment."
        ))
    }

    /// `write(name, text)`: why it could not be, when it could not.
    pub fn write(&self, name: &str, text: &str) -> Result<(), String> {
        self.put(name, |root, file| root.write(file, text.as_bytes()))
    }

    /// The same for what took hours, tried again for half a minute where another program holds the file (B1085). Never on the window's
    /// thread.
    pub fn insist(&self, name: &str, text: &str) -> Result<(), String> {
        self.put(name, |root, file| neue_profile::insist(|| root.write(file, text.as_bytes())))
    }

    fn put(&self, name: &str, write: impl FnOnce(&DataRoot, &str) -> Result<(), Refusal>) -> Result<(), String> {
        let Some(root) = &self.root else { return Ok(()) };
        let file = self.path(name);
        let folder = file.rsplit_once('/').map_or(self.folder, |(folder, _)| folder);
        root.create_dir(folder).and_then(|()| write(root, &file)).map_err(|refusal| refusal.to_string())
    }

    /// `list(folder, ends)`: the files of a folder under the page's own whose names end so, in no order.
    pub fn list(&self, folder: &str, ends: &str) -> Vec<Found> {
        let Some(root) = &self.root else { return Vec::new() };
        let folder = self.path(folder);
        let names = root.list(&folder).unwrap_or_default().into_iter().filter(|name| name.ends_with(ends));
        let found = names.filter_map(|name| {
            let stat =
                root.file_path(&format!("{folder}/{name}")).ok()?.metadata().ok().filter(std::fs::Metadata::is_file)?;
            let since = stat.modified().ok().and_then(|at| at.duration_since(UNIX_EPOCH).ok());
            let modified = since.and_then(|since| i64::try_from(since.as_millis()).ok()).unwrap_or(0);
            Some(Found { name, length: stat.len(), modified })
        });
        found.collect()
    }

    /// `delete(name)`: a file taken away; why it could not be. One that is not there is.
    pub fn remove(&self, name: &str) -> Result<(), String> {
        let Some(root) = &self.root else { return Ok(()) };
        let file = self.path(name);
        if root.is_none(&file) {
            return Ok(());
        }
        root.remove_file(&file).map_err(|refusal| refusal.to_string())
    }

    /// A folder of it taken away with everything in it; why the first thing that stayed did.
    pub fn remove_all(&self, folder: &str) -> Result<(), String> {
        let Some(root) = &self.root else { return Ok(()) };
        let mut why = None;
        for file in root.files(&self.path(folder)).map_err(|refusal| refusal.to_string())? {
            why = why.or(root.remove_file(&file).err());
        }
        why.map_or(Ok(()), |refusal| Err(refusal.to_string()))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::kept_pages::{self, From};

    /// Read ahead of the page, and then a restore puts others in their place before it has them: what the table has is what is there.
    #[test]
    fn what_was_read_ahead_of_a_restore_is_let_go_of() {
        let data = DataRoot::scratch().expect("a folder");
        let root = data.root();
        let mut app = crate::sync::app_in(root);
        let lines = |text: &str| root.write("duel/lines.txt", text.as_bytes()).expect("written");
        root.create_dir("duel").expect("made");
        lines("draw 1");
        first_look::held_for(&mut app, Duration::from_mins(3));
        assert!(first_look::ready::<Files>(&mut app));
        lines("draw 2");
        kept_pages::read_again(&mut app, |folder| folder == "duel", From::Backup);
        assert!(first_look::ready::<Files>(&mut app));
        // And it is what was read ahead that the table is made of.
        lines("draw 3");
        let files = first_look::taken::<Files>(&app).expect("read ahead");
        assert_eq!(files.under(LINES, |text| Some(text.to_string())), Some(Kept::Read("draw 2".into())));
        assert!(first_look::taken::<Files>(&app).is_none(), "once");
    }

    /// A file whose very path is refused (here for its second name, on Windows as another takes its place) is there (B1422).
    #[test]
    fn a_file_whose_path_is_refused_is_not_taken_for_none() {
        let data = DataRoot::scratch().expect("a folder");
        let root = data.root();
        root.create_dir("duel").expect("made");
        root.write("duel/a.json", b"what was kept").expect("written");
        let at = root.file_path("duel/a.json").expect("its place");
        std::fs::hard_link(&at, at.with_file_name("b.json")).expect("linked");
        let store = Store::under(Some(root.clone()), "duel");
        let parse = |text: &str| Some(text.to_string());
        assert_eq!(store.read("a.json", parse), Kept::Unread);
        assert!(store.to_change("a.json", 1, parse).is_err() && store.remove("a.json").is_err());
        assert_eq!(store.read("c.json", parse), Kept::None);
        assert_eq!(store.to_change("c.json", 1, parse), Ok(None));
    }
}
