//! The Library (`library/WorldLibrary.kt`, `docs/world/DESKTOP.md` §10): everything Ai knows, listed from where it lives under
//! the data folder and never copied, opened a document at a time away from the frame's thread, and searched by walking its files
//! a window at a time, the shelf in view first, stopped by the next key. **Read only**: what Ai knows has one place to be
//! edited, and it is not here.

use std::fs::File;
use std::io::Read;
use std::sync::Arc;
use std::time::{Duration, Instant};

use neue_core::ai::library::library_catalog::{self, LibraryCatalog, LibraryDoc, Shelf};
use neue_core::ai::library::library_search::{self, LibraryHit, LibraryQuery};
use neue_core::ai::library::library_sections::{self, Section};
use neue_core::ai::library::{FileStat, LibraryFiles, LibraryReader};
use neue_core::kotlin;
use neue_core::world::desk::app_ref::BuiltInApp;
use neue_core::world::world::SCOPE_DECK;
use neue_profile::DataRoot;

use super::Worlds;
use crate::library;
use crate::shell::App;
use crate::webs::Webs;
use crate::work::{Asked, Came, Tell, Work};

/// `DEBOUNCE_MS`: a search waits this long for the next key.
const DEBOUNCE: Duration = Duration::from_millis(150);
/// `FLUSH_MS`: what is found is handed over this often.
const FLUSH: Duration = Duration::from_millis(80);
/// `CACHE_BYTES`: documents read are kept while they take no more than this together.
const CACHE_BYTES: usize = 32 * 1024 * 1024;
/// How much of a file is read at once.
const CHUNK: usize = 64 * 1024;

/// The data folder as the Library reads it (`DiskLibraryFiles`): what lies outside it is not there.
pub(super) struct Shelves(pub DataRoot);

/// `at(path)`: whether a path is one this reads: names with a `/` between them, and no way out.
fn plain(path: &str) -> bool {
    !path.contains([':', '\\']) && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

/// A file read a window at a time, its bytes read as Java reads UTF-8.
struct Pages {
    file: File,
    /// Bytes read that are not yet a whole letter.
    left: Vec<u8>,
    /// Letters read and not yet asked for, and how many of them have been.
    units: Vec<u16>,
    at: usize,
    over: bool,
}

impl Pages {
    fn fill(&mut self) {
        let mut buf = vec![0; CHUNK];
        while self.at >= self.units.len() && !self.over {
            // A file that stops reading ends where it did.
            let n = self.file.read(&mut buf).unwrap_or(0);
            self.over = n == 0;
            self.left.extend_from_slice(&buf[..n]);
            // What may be the start of a letter waits for the rest of it.
            let starts = self.left.iter().rev().take(3).position(|b| b & 0xC0 == 0xC0);
            let whole = match starts.map(|back| (back + 1, self.left[self.left.len() - back - 1])) {
                Some((held, first)) if !self.over && held < first.leading_ones() as usize => self.left.len() - held,
                _ => self.left.len(),
            };
            let rest = self.left.split_off(whole);
            let bytes = std::mem::replace(&mut self.left, rest);
            self.units = kotlin::decode_to_string(&bytes).encode_utf16().collect();
            self.at = 0;
        }
    }
}

impl LibraryReader for Pages {
    fn read(&mut self, into: &mut [u16]) -> Option<usize> {
        self.fill();
        let n = into.len().min(self.units.len() - self.at);
        if n == 0 && !into.is_empty() {
            return None;
        }
        into[..n].copy_from_slice(&self.units[self.at..self.at + n]);
        self.at += n;
        Some(n)
    }
}

impl LibraryFiles for Shelves {
    fn list(&self, dir: &str) -> Vec<FileStat> {
        if !plain(dir) {
            return Vec::new();
        }
        let stat = |path: String| {
            let meta = self.0.file_path(&path).ok()?.metadata().ok()?;
            let changed = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
            let of = |n: u128| i64::try_from(n).unwrap_or(i64::MAX);
            Some(FileStat { path, bytes: of(u128::from(meta.len())), updated: of(changed.as_millis()) })
        };
        self.0.files(dir).unwrap_or_default().into_iter().filter_map(stat).collect()
    }

    fn reader(&self, path: &str) -> Option<Box<dyn LibraryReader + '_>> {
        let file = File::open(self.0.file_path(path).ok().filter(|p| plain(path) && p.is_file())?).ok()?;
        Some(Box::new(Pages { file, left: Vec::new(), units: Vec::new(), at: 0, over: false }))
    }
}

/// `Opened`: a document as read.
#[derive(Debug)]
pub struct Opened {
    /// Which.
    pub doc: LibraryDoc,
    /// All its words.
    pub text: String,
    /// Its text as sections of blocks.
    pub sections: Vec<Section>,
    /// How much there is of it: `Guide · 41,200 words`.
    pub count: String,
}

/// What a search says.
enum Found {
    /// It has begun, now that nobody types.
    Began,
    /// More of it.
    Hits(Vec<LibraryHit>),
    /// It is over, and whether it stopped at its most.
    Ended(bool),
}

/// `WorldLibrary`: a part of [`Worlds`].
#[allow(clippy::struct_excessive_bools)] // What it is doing, each read alone.
pub struct Library {
    files: Option<DataRoot>,
    /// What there is to read.
    pub catalog: Arc<LibraryCatalog>,
    /// The catalogue has been read once.
    pub ready: bool,
    /// The shelf in view.
    pub shelf: Shelf,
    /// The deck the first shelf is about.
    pub deck: Option<String>,
    /// The decks there are, by id, with their names.
    pub decks: Vec<(String, String)>,
    /// The document open.
    pub opened: Option<Arc<Opened>>,
    /// The one being read.
    pub reading: Option<LibraryDoc>,
    /// Where to bring the reader to in the open document, once.
    pub jump: Option<i64>,
    /// What is searched for.
    pub query: String,
    /// What was found so far.
    pub hits: Vec<LibraryHit>,
    /// A search is under way.
    pub searching: bool,
    /// It stopped at its most: there is more.
    pub capped: bool,
    limit: usize,
    kept: Vec<Arc<Opened>>,
    lists: Option<Work<LibraryCatalog>>,
    reads: Option<Work<Option<Opened>>>,
    search: Option<Work<Found>>,
    /// Its window was in sight when it was last looked at.
    shown: bool,
}

impl Library {
    pub(super) fn new(files: Option<DataRoot>) -> Self {
        Library {
            files,
            catalog: Arc::new(LibraryCatalog { docs: Vec::new() }),
            ready: false,
            shelf: Shelf::ThisDeck,
            deck: None,
            decks: Vec::new(),
            opened: None,
            reading: None,
            jump: None,
            query: String::new(),
            hits: Vec::new(),
            searching: false,
            capped: false,
            limit: library_search::MAX_HITS,
            kept: Vec::new(),
            lists: None,
            reads: None,
            search: None,
            shown: false,
        }
    }

    /// `refresh(decks, webs)`: the catalogue read again, its documents called by the decks' and the webs' names.
    pub fn refresh(&mut self, app: &App, decks: Vec<(String, String)>, webs: Vec<(String, String)>) {
        self.decks.clone_from(&decks);
        let Some(root) = self.files.clone() else {
            self.ready = true;
            return;
        };
        let work = Work::begin("the World's catalogue", app.waker.clone(), move |_, tell| {
            tell.say(library_catalog::build(&Shelves(root), &decks, &webs));
        });
        self.lists = work.ok();
    }

    /// `shelved()`: the documents of the shelf in view.
    pub fn shelved(&self) -> Vec<LibraryDoc> {
        self.catalog.shelf(self.shelf, self.deck.as_deref())
    }

    /// `open(doc, at)`: a document opened to read, at a place in it.
    pub fn open(&mut self, app: &App, doc: &LibraryDoc, at: Option<i64>) {
        self.jump = at;
        if let Some(i) = self.kept.iter().position(|o| o.doc.path == doc.path) {
            // One written anew since it was read is read again (B657).
            let there = self.kept.remove(i);
            if !another(doc, &there.doc) {
                self.kept.push(Arc::clone(&there));
                self.opened = Some(there);
                (self.reading, self.reads) = (None, None);
                return;
            }
        }
        self.reading = Some(doc.clone());
        let (root, doc) = (self.files.clone(), doc.clone());
        let work = Work::begin("a document of the World's", app.waker.clone(), move |_, tell| {
            let read = root.and_then(|root| Shelves(root).text(&doc.path)).map(|text| Opened {
                sections: library_sections::split(&text),
                count: library_catalog::count(&doc, &text),
                doc,
                text,
            });
            tell.say(read);
        });
        self.reads = work.ok();
        if self.reads.is_none() {
            (self.reading, self.opened) = (None, None);
        }
    }

    /// `close()`: back to the shelves.
    pub fn close(&mut self) {
        (self.opened, self.reading, self.reads) = (None, None, None);
    }

    /// `search(q)`: once nobody has typed for a moment, the last search stopped.
    pub fn search(&mut self, app: &App, query: &str) {
        self.query = query.to_string();
        self.limit = library_search::MAX_HITS;
        self.restart(app, true);
    }

    /// `more()`: as many again.
    pub fn more(&mut self, app: &App) {
        self.limit += library_search::MAX_HITS;
        self.restart(app, false);
    }

    fn restart(&mut self, app: &App, waits: bool) {
        self.search = None;
        self.searching = false;
        let (Some(query), Some(root)) = (LibraryQuery::parse(&self.query), self.files.clone()) else {
            self.hits = Vec::new();
            self.capped = false;
            return;
        };
        let (docs, limit) = (self.catalog.ordered(&self.shelved()), self.limit);
        let work = Work::begin("a search of the World's", app.waker.clone(), move |asked, tell| {
            if waits && !rested(asked) {
                return;
            }
            tell.say(Found::Began);
            tell.say(Found::Ended(walked(&Shelves(root), &docs, &query, limit, (asked, tell)) >= limit));
        });
        self.search = work.ok();
    }

    /// Whether a search waits or is under way.
    pub fn seeks(&self) -> bool {
        self.search.is_some()
    }

    /// `grouped()`: what was found, by document, in the order they were walked.
    pub fn grouped(&self) -> Vec<(&LibraryDoc, Vec<&LibraryHit>)> {
        let mut out: Vec<(&LibraryDoc, Vec<&LibraryHit>)> = Vec::new();
        for hit in &self.hits {
            match out.iter_mut().find(|(doc, _)| doc.path == hit.doc.path) {
                Some((_, hits)) => hits.push(hit),
                None => out.push((&hit.doc, vec![hit])),
            }
        }
        out
    }

    /// What came of what is under way. Whether anything did.
    fn hear(&mut self, app: &App) -> bool {
        let mut heard = false;
        while let Some(came) = self.lists.as_ref().and_then(Work::next) {
            heard = true;
            if let Came::Found(catalog) = came {
                (self.catalog, self.ready) = (Arc::new(catalog), true);
                // The document on the page was written anew since it was read: read again, where it stands (B657).
                let now = self.opened.as_ref().and_then(|o| self.catalog.docs.iter().find(|d| d.path == o.doc.path));
                let now = now.filter(|now| self.opened.as_ref().is_some_and(|o| another(now, &o.doc))).cloned();
                if let Some(now) = now {
                    self.open(app, &now, self.jump);
                }
            } else {
                self.lists = None;
            }
        }
        while let Some(came) = self.reads.as_ref().and_then(Work::next) {
            heard = true;
            self.opened = match came {
                Came::Found(read) => read.map(Arc::new),
                Came::Died(_) | Came::Over => None,
            };
            (self.reading, self.reads) = (None, None);
            if let Some(opened) = &self.opened {
                self.kept.push(Arc::clone(opened));
                let size: usize = self.kept.iter().map(|o| kotlin::length(&o.text) * 2).sum();
                if size > CACHE_BYTES && self.kept.len() > 1 {
                    self.kept.remove(0);
                }
            }
        }
        while let Some(came) = self.search.as_ref().and_then(Work::next) {
            heard = true;
            match came {
                Came::Found(Found::Began) => {
                    self.hits = Vec::new();
                    (self.searching, self.capped) = (true, false);
                }
                Came::Found(Found::Hits(hits)) => self.hits.extend(hits),
                Came::Found(Found::Ended(capped)) => (self.searching, self.capped) = (false, capped),
                Came::Died(_) | Came::Over => (self.search, self.searching) = (None, false),
            }
        }
        heard
    }
}

/// `isAnother`: whether the file `now` is not as it was when `was` was read.
fn another(now: &LibraryDoc, was: &LibraryDoc) -> bool {
    (now.bytes, now.updated) != (was.bytes, was.updated)
}

/// A moment with no key in it. Whether it was not stopped in that time.
fn rested(asked: &Asked) -> bool {
    let until = Instant::now() + DEBOUNCE;
    while Instant::now() < until && !asked.stopped() {
        std::thread::sleep(Duration::from_millis(5));
    }
    !asked.stopped()
}

/// The search itself: what it finds handed over a few times a second, and never a drawing a line found. How many it found.
fn walked(
    files: &Shelves,
    docs: &[LibraryDoc],
    query: &LibraryQuery,
    limit: usize,
    (asked, tell): (&Asked, &Tell<Found>),
) -> usize {
    let (mut found, mut last) = (Vec::new(), Instant::now());
    let mut keep = |hit: LibraryHit| {
        found.push(hit);
        if last.elapsed() >= FLUSH {
            tell.say(Found::Hits(std::mem::take(&mut found)));
            last = Instant::now();
        }
    };
    let many = library_search::walk(files, docs, query, limit, &mut || asked.stopped(), &mut keep);
    tell.say(Found::Hits(found));
    many
}

impl Worlds {
    /// The Library's window comes in sight: the catalogue is read again, and the first shelf is the world's own deck's.
    pub(super) fn follow_library(&mut self, app: &mut App) {
        let window = self.desk.desk.window(BuiltInApp::Library.id());
        let shown = self.desk.avatar.shown && window.is_some_and(|w| !w.minimised);
        if shown && !self.library.shown {
            let (decks, webs) = app.with(|webs: &mut Webs, app| {
                webs.follow(app);
                let decks = webs.saved().iter().map(|d| (d.entry.id.clone(), d.entry.name.clone())).collect();
                (decks, webs.library().webs.iter().map(|w| (w.id.clone(), w.name.clone())).collect())
            });
            if self.library.deck.is_none() {
                let scope = self.open.as_ref().and_then(|w| w.scope.as_deref());
                let own = scope.and_then(|scope| scope.strip_prefix(SCOPE_DECK)).map(str::to_string);
                self.library.deck = own.or_else(|| app.builder.deck_id.clone());
            }
            self.library.refresh(app, decks, webs);
        }
        self.library.shown = shown;
    }

    pub(super) fn hear_library(&mut self, app: &App) -> bool {
        self.library.hear(app)
    }
}

/// `DAY`: a day as the Library says it, `d MMM yyyy`, where the person is.
pub(crate) fn day(app: &App, at: i64) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let (year, month, day) = library::civil(at.saturating_add((app.zone)(at)).div_euclid(86_400_000));
    let month = MONTHS[usize::try_from(month - 1).unwrap_or(0) % 12];
    format!("{day} {month} {year}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_that_leads_out_is_none_of_the_librarys() {
        assert!(plain("ai/guides/d-a.md") && plain("ai"));
        for out in
            ["", "/ai", "ai/", "ai//a", "./ai", "ai/.", "..", "ai/../secrets/a", "C:/ai", "c:a", "ai\\a", "\\\\host\\a"]
        {
            assert!(!plain(out), "{out:?}");
        }
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        root.create_dir("ai/decks").expect("made");
        root.write("ai/decks/a.md", b"word").expect("written");
        std::fs::write(dir.path().join("out.md"), "not here").expect("written");
        let shelves = Shelves(root);
        assert_eq!(shelves.list("ai").len(), 1);
        assert!(shelves.reader("ai/decks/a.md").is_some());
        for no in ["ai/decks", "ai/decks/none.md", "../out.md", "ai/../../out.md", "ai//decks/a.md"] {
            assert!(shelves.reader(no).is_none(), "{no}");
        }
        assert!(shelves.list("..").is_empty() && shelves.list("ai/../ai").is_empty());
    }
}
