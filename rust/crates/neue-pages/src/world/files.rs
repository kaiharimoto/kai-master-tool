//! A world's files: `world/<id>/world.json`, its `log.jsonl`, and its own under `files/`, each written whole beside itself
//! and put in its place.

use neue_core::json::{self, Element};
use neue_core::kotlin;
use neue_core::sync::sha256;
use neue_core::world::world::{World, WorldEvent};
use neue_core::world::world_codec;
use neue_core::world::world_limits::MAX_FILE;
use neue_profile::DataRoot;

/// What tells one writing of a file from another.
pub type Stamp = (u64, Option<std::time::SystemTime>);

/// The worlds' folder.
const FOLDER: &str = "world";
/// What was in a file this version read only a part of, before it was written over.
const ASIDE: &str = "unread";

/// What a file held.
pub(super) enum Kept<T> {
    /// It is not there.
    None,
    /// It was read.
    Read(T),
    /// It is there, and is not one this version can read.
    Unread,
}

/// The files; nothing is kept for a scene, which has no folder.
#[derive(Debug, Clone)]
pub(super) struct WorldFiles {
    root: Option<DataRoot>,
}

impl WorldFiles {
    pub fn new(root: Option<DataRoot>) -> Self {
        WorldFiles { root }
    }

    pub fn root(&self) -> Option<&DataRoot> {
        self.root.as_ref()
    }

    /// `world/<id>`.
    pub fn folder(id: &str) -> String {
        format!("{FOLDER}/{id}")
    }

    /// `world/<id>/files`.
    pub fn files_folder(id: &str) -> String {
        format!("{FOLDER}/{id}/files")
    }

    /// `world/<id>/files/<path>`.
    pub fn file(id: &str, path: &str) -> String {
        format!("{FOLDER}/{id}/files/{path}")
    }

    /// The folders that may hold a world.
    pub fn worlds(&self) -> Vec<String> {
        let mut ids = self.root.as_ref().and_then(|root| root.list(FOLDER).ok()).unwrap_or_default();
        ids.sort();
        ids
    }

    /// Whether there is a folder of that name.
    pub fn there(&self, id: &str) -> bool {
        !self.is_none(&Self::folder(id))
    }

    fn path(&self, at: &str) -> Option<std::path::PathBuf> {
        self.root.as_ref()?.file_path(at).ok()
    }

    /// A world, as `world.json` has it.
    pub fn world(&self, id: &str) -> Kept<World> {
        let at = format!("{}/world.json", Self::folder(id));
        if self.is_none(&at) {
            return Kept::None;
        }
        // Its folder is its name: a file that says another would be kept in that one's place.
        let read = world_codec::decode(self.whole_text(&at).as_deref()).map(|w| World { id: id.to_string(), ..w });
        read.map_or(Kept::Unread, Kept::Read)
    }

    /// `save(w)`. A file this version read only a part of is kept beside it before it is written over.
    pub fn save(&self, w: &World) -> Result<(), String> {
        let at = format!("{}/world.json", Self::folder(&w.id));
        if let Some(there) = self.to_change(&at)? {
            self.keep_aside(&there, &at, |root| {
                let boards = match root.get("boards") {
                    Some(Element::Array(items)) => items.len(),
                    _ => 0,
                };
                world_codec::decode(Some(&there)).is_some_and(|w| w.boards.len() == boards)
            })?;
        }
        let text = world_codec::encode(w).map_err(|_| "a board's place is no number".to_string())?;
        self.write(&at, &text)
    }

    /// `there`, the text of the file at `at`, put in a file beside it unless `whole` says all of it was read.
    pub fn keep_aside(&self, there: &str, at: &str, whole: impl FnOnce(&json::Object) -> bool) -> Result<(), String> {
        let read = match json::parse(there) {
            Ok(Element::Object(root)) => whole(&root),
            _ => kotlin::is_blank(there),
        };
        if read {
            return Ok(());
        }
        let aside = at.strip_suffix(".json").map_or_else(|| format!("{at}.{ASIDE}"), |a| format!("{a}.{ASIDE}.json"));
        // Each that differs is kept, the later ones by their hash: a newer version may write one again after every sync.
        match self.to_change(&aside)? {
            Some(first) if first == there => return Ok(()),
            None => return self.write(&aside, there),
            Some(_) => {}
        }
        let hash = &sha256::hex_text(there)[..16];
        let own = aside.replacen(ASIDE, &format!("{ASIDE}-{hash}"), 1);
        if self.is_none(&own) { self.write(&own, there) } else { Ok(()) }
    }

    /// The world's own files, in order: none whose name begins with a dot, and none half written.
    pub fn files(&self, id: &str) -> Vec<String> {
        let folder = Self::files_folder(id);
        let all = self.root.as_ref().and_then(|root| root.files(&folder).ok()).unwrap_or_default();
        all.iter().filter_map(|f| f.strip_prefix(&folder)?.strip_prefix('/')).map(str::to_string).collect()
    }

    /// Whether there is surely nothing at `at`: a file that is there and cannot be looked at now is not none.
    pub fn is_none(&self, at: &str) -> bool {
        self.root.as_ref().is_none_or(|root| root.is_none(at))
    }

    /// The text of the file at `at`, which is about to be written: none only where there is none.
    fn to_change(&self, at: &str) -> Result<Option<String>, String> {
        match self.whole_text(at) {
            None if !self.is_none(at) => Err(crate::tools::unread(at)),
            text => Ok(text),
        }
    }

    /// The text of the file at `at`, all of it: a world's own, its log and its desktop's.
    pub fn whole_text(&self, at: &str) -> Option<String> {
        Some(kotlin::decode_to_string(&self.root.as_ref()?.read(at).ok()?))
    }

    /// The text of the file at `at`, as much of it as a world holds.
    pub fn text(&self, at: &str) -> Option<String> {
        let mut text = self.whole_text(at)?;
        if text.len() > MAX_FILE
            && let Some((end, _)) = text.char_indices().nth(MAX_FILE)
        {
            text.truncate(end);
        }
        Some(text)
    }

    /// The bytes of the file at `at`; none when there is no file.
    pub fn size(&self, at: &str) -> Option<u64> {
        self.path(at)?.metadata().ok().filter(std::fs::Metadata::is_file).map(|m| m.len())
    }

    /// How long the file at `at` is and when it was last written: another when it is another.
    pub fn stamp(&self, at: &str) -> Option<Stamp> {
        let file = self.path(at)?.metadata().ok().filter(std::fs::Metadata::is_file)?;
        Some((file.len(), file.modified().ok()))
    }

    /// `text` in the file at `at`, its folder made.
    pub fn write(&self, at: &str, text: &str) -> Result<(), String> {
        let Some(root) = &self.root else { return Ok(()) };
        if let Some((folder, _)) = at.rsplit_once('/') {
            root.create_dir(folder).map_err(|e| e.to_string())?;
        }
        root.write(at, text.as_bytes()).map_err(|e| e.to_string())
    }

    /// `text` in the world's own file `path`.
    pub fn write_file(&self, id: &str, path: &str, text: &str) -> Result<(), String> {
        self.write(&Self::file(id, path), text)
    }

    /// The file at `from` as the file at `to`, byte for byte: it may be a picture.
    pub fn renamed(&self, from: &str, to: &str) -> Result<(), String> {
        let Some(root) = &self.root else { return Ok(()) };
        let bytes = root.read(from).map_err(|e| e.to_string())?;
        if let Some((folder, _)) = to.rsplit_once('/') {
            root.create_dir(folder).map_err(|e| e.to_string())?;
        }
        root.write(to, &bytes).map_err(|e| e.to_string())?;
        self.remove(from)
    }

    /// The file at `at` taken away.
    pub fn remove(&self, at: &str) -> Result<(), String> {
        self.root.as_ref().map_or(Ok(()), |root| root.remove_file(at).map_err(|e| e.to_string()))
    }

    /// Whether a program was ever begun in a world.
    pub fn ran_programs(&self, id: &str) -> bool {
        self.path(&format!("{}/.py", Self::folder(id))).is_some_and(|p| p.is_dir())
    }

    /// What says that somebody who had read outside changed a world.
    fn outside_file(id: &str) -> String {
        format!("{}/outside", Self::folder(id))
    }

    /// Whether a world was marked so.
    pub fn marked_outside(&self, id: &str) -> bool {
        self.path(&Self::outside_file(id)).is_some_and(|p| p.is_file())
    }

    /// It is, from now on.
    pub fn mark_outside(&self, id: &str) -> Result<(), String> {
        self.write(&Self::outside_file(id), "1")
    }

    fn log_file(id: &str) -> String {
        format!("{}/log.jsonl", Self::folder(id))
    }

    /// What happened in a world, as far as it reads.
    pub fn log(&self, id: &str) -> Vec<WorldEvent> {
        world_codec::events(self.whole_text(&Self::log_file(id)).as_deref())
    }

    /// One thing more that happened.
    pub fn append_log(&self, id: &str, e: &WorldEvent) -> Result<(), String> {
        let Some(root) = &self.root else { return Ok(()) };
        root.create_dir(&Self::folder(id)).map_err(|e| e.to_string())?;
        root.append_entry(&Self::log_file(id), format!("{}\n", world_codec::line(e)).as_bytes())
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A world whose file is held for a moment is not saved over, nor is the copy kept beside it of what a newer app wrote (B1422).
    #[test]
    fn a_world_that_cannot_be_read_now_is_not_written_over() {
        let data = DataRoot::scratch().expect("a folder");
        let root = data.root();
        let files = WorldFiles::new(Some(root.clone()));
        let world = World::new("w1", "Lamps");
        files.save(&world).expect("kept");
        let (at, aside) = ("world/w1/world.json", format!("world/w1/world.{ASIDE}.json"));
        let newer = r#"{"id":"w1","boards":[7]}"#;
        root.write(at, newer.as_bytes()).expect("a newer app's");
        root.write(&aside, b"kept before").expect("another");
        for held in [at, &aside] {
            root.refuse(held, u32::MAX);
            assert!(files.save(&world).is_err(), "{held}");
            root.refuse(held, 0);
            assert_eq!(root.read(at).expect("there"), newer.as_bytes(), "{held}");
            assert_eq!(root.read(&aside).expect("there"), b"kept before", "{held}");
        }
        root.refuse_place("world/w1", true);
        assert!(files.there("w1"), "another would be made in its place");
        root.refuse_place("world/w1", false);
        files.save(&world).expect("kept");
        assert_eq!(root.files("world/w1").expect("listed").len(), 3, "each is kept");
    }
}
