//! `core/ai/library`: everything Ai knows, listed from where it lives, searched by walking and drawn a block at a time. The
//! folder and its documents are handed in as [`LibraryFiles`]; nothing here opens a file.

pub mod library_catalog;
pub mod library_knowledge;
pub mod library_search;
pub mod library_sections;

/// `FileStat`: a file the Library can see: its path under the data folder, its size and when it changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileStat {
    /// Its path, `/` between folders.
    pub path: String,
    /// Its size.
    pub bytes: i64,
    /// When it changed.
    pub updated: i64,
}

/// `LibraryReader`: a document read a window at a time, in Kotlin's own characters, so a window may end in the middle of a
/// pair.
pub trait LibraryReader {
    /// Fills `into` from its start and says how many, or none at the end.
    fn read(&mut self, into: &mut [u16]) -> Option<usize>;
}

/// `LibraryFiles`: the data folder, read-only. An implementation refuses anything that would leave it.
pub trait LibraryFiles {
    /// Every file under `dir`, folder in folder, or none when there is no such folder.
    fn list(&self, dir: &str) -> Vec<FileStat>;

    /// A reader over a path's text, or none when it is not there.
    fn reader(&self, path: &str) -> Option<Box<dyn LibraryReader + '_>>;

    /// A path's text whole, for a document opened to read.
    fn text(&self, path: &str) -> Option<String> {
        let mut r = self.reader(path)?;
        let mut out = Vec::new();
        let mut buf = vec![0; library_search::WINDOW];
        while let Some(n) = r.read(&mut buf) {
            out.extend_from_slice(&buf[..n]);
        }
        Some(super::text_of(&out))
    }
}
