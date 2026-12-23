//! `core/ai/library/LibraryKnowledge.kt`: `ygo.knowledge` over the Library, read-only. Only what the catalogue lists can be
//! read, never a path a script makes up, and a read is a page.
//!
//! Parity lane: `ai-library`.

use super::LibraryFiles;
use super::library_catalog::{LibraryCatalog, LibraryDoc};
use super::library_search::{self, LibraryQuery};
use crate::world::world_api::{KnownDoc, KnownHit, WorldKnowledge};
use crate::world::world_limits::{KNOWLEDGE_HITS, KNOWLEDGE_PAGE, WorldPage};

/// `LibraryKnowledge(files, catalog)`: the catalogue is asked for on every call, so a script sees what Ai knows as of now.
pub struct LibraryKnowledge<'a> {
    files: &'a dyn LibraryFiles,
    catalog: &'a dyn Fn() -> LibraryCatalog,
}

impl<'a> LibraryKnowledge<'a> {
    /// Over `files`, listed by `catalog`.
    #[must_use]
    pub fn new(files: &'a dyn LibraryFiles, catalog: &'a dyn Fn() -> LibraryCatalog) -> Self {
        Self { files, catalog }
    }
}

fn known(d: &LibraryDoc) -> KnownDoc {
    KnownDoc {
        path: d.path.clone(),
        kind: d.kind.name().to_string(),
        scope: d.scope.clone(),
        title: d.title.clone(),
        bytes: d.bytes,
        updated: d.updated,
    }
}

impl WorldKnowledge for LibraryKnowledge<'_> {
    fn list(&self, scope: Option<&str>) -> Vec<KnownDoc> {
        (self.catalog)().scoped(scope).iter().map(known).collect()
    }

    fn read(&self, path: &str, from: i32) -> Option<(KnownDoc, WorldPage)> {
        let catalog = (self.catalog)();
        let doc = catalog.doc(path)?;
        let text = self.files.text(&doc.path)?;
        Some((known(doc), WorldPage::of(&text, from, KNOWLEDGE_PAGE)))
    }

    fn search(&self, q: &str, scope: Option<&str>, limit: i32) -> Vec<KnownHit> {
        let Some(query) = LibraryQuery::parse(q) else { return Vec::new() };
        let limit = usize::try_from(limit.clamp(1, KNOWLEDGE_HITS)).unwrap_or(1);
        let mut out = Vec::new();
        library_search::walk(self.files, &(self.catalog)().scoped(scope), &query, limit, &mut || false, &mut |hit| {
            out.push(KnownHit { doc: known(&hit.doc), offset: hit.offset, line: hit.line });
        });
        out
    }
}
