//! A file of the brain as the dialog shows it (`BrainFile`): its words, its entries, and its blocks one entry each, so that a
//! list of them is made only as far as it is seen. Past [`WHOLE`] characters it is edited a page of entries at a time.

use neue_core::ai::memory::ai_memory::{self, MemoryDoc, MemoryKind};
use neue_core::ai::memory::persona;
use neue_core::ai::skills::skills;
use neue_core::ai::text::chat_markdown::{self, Block};
use neue_core::kotlin;
use neue_profile::DataRoot;

/// How long a file is edited whole, in UTF-16 units: one field never holds a megabyte.
const WHOLE: usize = 60_000;
/// The entries on a page.
const PAGE: usize = 200;

/// A file read.
pub(super) struct File {
    path: String,
    /// What is in the file; none when there is none yet.
    pub raw: Option<String>,
    text: String,
    /// Its entries, for a memory; none for the voice and the skills.
    doc: Option<MemoryDoc>,
    /// What it reads as, an entry a block.
    pub blocks: Vec<Block>,
}

impl File {
    /// `BrainFile.read`: the voice under `name` where none has been written.
    pub fn read(root: &DataRoot, path: &str, name: &str) -> Result<Self, String> {
        Ok(Self::of(path, super::on_disk(root, path)?, name))
    }

    /// The file at `path` that says `raw`.
    pub fn of(path: &str, raw: Option<String>, name: &str) -> Self {
        let own = || if path == persona::FILE { persona::default(name) } else { String::new() };
        let text = raw.clone().unwrap_or_else(own);
        let memory = path.strip_suffix(".md").is_some() && path != persona::FILE && !skills::is_path(path);
        let blocks = chat_markdown::parse(&text, false).into_iter().flat_map(|block| match block {
            Block::Bullets(items) => items.into_iter().map(|item| Block::Bullets(vec![item])).collect(),
            Block::Numbered(items, start) => {
                items.into_iter().zip(start..).map(|(item, n)| Block::Numbered(vec![item], n)).collect()
            }
            other => vec![other],
        });
        File {
            path: path.to_string(),
            blocks: blocks.collect(),
            doc: memory.then(|| ai_memory::parse(&text)),
            raw,
            text,
        }
    }

    pub fn entries(&self) -> usize {
        self.doc.as_ref().map_or(0, |doc| doc.entries.len())
    }

    /// The place of `entry` among its entries.
    pub fn place(&self, entry: &str) -> Option<usize> {
        self.doc.as_ref()?.entries.iter().position(|of| of == entry)
    }

    pub fn paged(&self) -> bool {
        self.text.encode_utf16().count() > WHOLE && self.entries() > PAGE
    }

    pub fn pages(&self) -> usize {
        if self.paged() { self.entries().div_ceil(PAGE) } else { 1 }
    }

    /// Where the entries of `page` start, and where the next page's do.
    pub fn page_range(&self, page: usize) -> (usize, usize) {
        let from = page.min(self.pages() - 1) * PAGE;
        (from, self.entries().min(from + PAGE))
    }

    /// What is edited on `page`: the whole file, or that page's entries.
    pub fn edited(&self, page: usize) -> String {
        let Some(doc) = self.doc.as_ref().filter(|_| self.paged()) else { return self.text.clone() };
        let (from, to) = self.page_range(page);
        let mut out = String::new();
        for entry in &doc.entries[from..to] {
            out.push_str("- ");
            out.push_str(entry);
            out.push('\n');
        }
        out
    }

    /// The whole file with `page` edited to `typed`, the others and the heading as they were read.
    pub fn with_page(&self, page: usize, typed: &str) -> String {
        let Some(doc) = self.doc.as_ref().filter(|_| self.paged()) else { return typed.to_string() };
        let (from, to) = self.page_range(page);
        let mine = ai_memory::parse(typed);
        let mine = mine.preamble.into_iter().filter(|line| !kotlin::is_blank(line)).chain(mine.entries);
        let entries = doc.entries[..from].iter().cloned().chain(mine).chain(doc.entries[to..].iter().cloned());
        MemoryDoc { preamble: doc.preamble.clone(), entries: entries.collect() }.render()
    }

    /// How full it is: the profile against its bound, and the ones with none by their entries and size.
    pub fn fullness(&self) -> Option<String> {
        let own = |kind: &MemoryKind| match kind.file().split_once("%s") {
            Some((folder, _)) => self.path.starts_with(folder),
            None => self.path == kind.file(),
        };
        let kind = MemoryKind::ENTRIES.into_iter().find(own)?;
        let doc = self.doc.as_ref()?;
        let used = doc.used();
        if kind.bounded() {
            return Some(format!("{}% full", used * 100 / kind.limit()));
        }
        let size = if used >= 1_000 { format!("{}k characters", used / 1_000) } else { format!("{used} characters") };
        let many = if doc.entries.len() == 1 { "entry" } else { "entries" };
        Some(format!("{} {many} \u{b7} {size} \u{b7} no cap", doc.entries.len()))
    }
}
