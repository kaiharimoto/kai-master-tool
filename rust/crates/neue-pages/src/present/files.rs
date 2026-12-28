//! Present's files (`PresentFiles.kt`): `present/<id>.json`, a presentation each, and `present/media/`, its pictures, named by
//! what they are. Only opaque names: nothing in a presentation can name a file outside its folder.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use neue_core::kotlin;
use neue_core::present::present_codec;
use neue_core::present::present_model::Presentation;
use neue_core::sync::sha256;
use neue_profile::DataRoot;

use crate::pages::duel::store::is_file_of_nothing;

/// The page's folder in the app's.
const FOLDER: &str = "present";
/// Its pictures'.
const MEDIA: &str = "present/media";
/// The largest a picture may be, in bytes.
pub const LARGEST: usize = 16_777_216;

/// `validId(id)`.
pub fn valid_id(id: &str) -> bool {
    (1..=128).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// `validMedia(name)`: sixteen figures of a hash and an extension.
pub fn valid_media(name: &str) -> bool {
    let small = |b: u8| b.is_ascii_digit() || b.is_ascii_lowercase();
    name.split_once('.').is_some_and(|(hash, extension)| {
        hash.len() == 16
            && hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            && (1..=8).contains(&extension.len())
            && extension.bytes().all(small)
    })
}

/// `mediaName(bytes, extension)`: what a picture is called, by what it is, so one added twice is one file.
///
/// # Errors
///
/// An extension no picture's name may have.
pub fn media_name(bytes: &[u8], extension: &str) -> Result<String, String> {
    let extension = kotlin::lowercase(extension);
    let extension = match extension.as_str() {
        it if kotlin::is_blank(it) => "png",
        "jpeg" => "jpg",
        it => it,
    };
    let name = format!("{}.{extension}", &sha256::hex(bytes)[..16]);
    if valid_media(&name) { Ok(name) } else { Err("Invalid picture extension.".to_string()) }
}

/// What the folder holds, read.
#[derive(Debug, Default)]
pub struct Read {
    /// The presentations, newest first.
    pub library: Vec<Arc<Presentation>>,
    /// The files that are there and this version cannot read, by name: they are left alone, and said.
    pub unread: Vec<String>,
}

/// The folder. A clone is the same one: writes of a presentation take turns, whichever thread they are on.
#[derive(Debug, Clone, Default)]
pub struct Files {
    root: Option<DataRoot>,
    written: Arc<Mutex<Turns>>,
}

#[derive(Debug, Default)]
struct Turns {
    /// The turn of the last write of each, so an older one is never put over it.
    last: HashMap<String, i64>,
    /// Those deleted: no write of one still on its way brings its file back.
    gone: HashSet<String>,
}

impl Files {
    /// The folder in the app's own; without one, as for a scene, nothing is kept.
    pub fn new(root: Option<DataRoot>) -> Self {
        Files { root, written: Arc::default() }
    }

    fn turns(&self) -> MutexGuard<'_, Turns> {
        self.written.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn there(root: &DataRoot, file: &str) -> bool {
        root.file_path(file).is_ok_and(|path| path.exists())
    }

    /// Whether there is nothing in `file` that a write could take: `FileToChange` has it for none.
    fn nothing(root: &DataRoot, file: &str) -> bool {
        root.read(file)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .is_some_and(|text| is_file_of_nothing(&text))
    }

    fn parse(root: &DataRoot, id: &str) -> Option<Presentation> {
        let bytes = root.read(&format!("{FOLDER}/{id}.json")).ok()?;
        present_codec::decode(Some(&String::from_utf8(bytes).ok()?)).filter(|p| p.id == id)
    }

    /// `readAll()`.
    pub fn read_all(&self) -> Read {
        let Some(root) = &self.root else { return Read::default() };
        let mut read = Read::default();
        for name in root.list(FOLDER).unwrap_or_default() {
            let Some(id) = name.strip_suffix(".json") else { continue };
            if !root.file_path(&format!("{FOLDER}/{name}")).is_ok_and(|path| path.is_file()) {
                continue;
            }
            match Self::parse(root, id) {
                Some(p) => read.library.push(Arc::new(p)),
                None => read.unread.push(name),
            }
        }
        read.library.sort_by_key(|p| std::cmp::Reverse(p.updated_at));
        read.unread.sort_unstable();
        read
    }

    /// `writeFile(p, n)`: `p` put in its file, unless a later turn's is there. A file this version cannot read is never written
    /// over.
    ///
    /// # Errors
    ///
    /// Why it could not be, in words.
    pub fn write(&self, p: &Presentation, turn: i64) -> Result<(), String> {
        let Some(root) = &self.root else { return Ok(()) };
        let mut written = self.turns();
        let before = written.last.get(&p.id).copied();
        if written.gone.contains(&p.id) || before.is_some_and(|before| before >= turn) {
            return Ok(());
        }
        if !valid_id(&p.id) {
            return Err("Invalid presentation identifier.".to_string());
        }
        let file = format!("{FOLDER}/{}.json", p.id);
        let unread = || Self::parse(root, &p.id).is_none() && !Self::nothing(root, &file);
        if before.is_none() && Self::there(root, &file) && unread() {
            return Err(format!("{file} is there and cannot be read by this version."));
        }
        let text = present_codec::encode(p).map_err(|why| why.to_string())?;
        root.create_dir(FOLDER).and_then(|()| root.write(&file, text.as_bytes())).map_err(|why| why.to_string())?;
        written.last.insert(p.id.clone(), turn);
        Ok(())
    }

    /// The presentation the entry `name` of a backup is, where its file here holds the very `bytes` of it: a restore put it back.
    /// The file has `turn` then, so that an older write already on its way is passed over and does not land on what came back.
    pub fn is_back(&self, name: &str, bytes: &[u8], turn: i64) -> Option<Presentation> {
        let id = name.strip_prefix(FOLDER)?.strip_prefix('/')?.strip_suffix(".json").filter(|id| valid_id(id))?;
        let mut turns = self.turns();
        let there = self.root.as_ref()?.read(name).ok()?;
        let back = (there == bytes).then(|| present_codec::decode(std::str::from_utf8(bytes).ok()))?;
        let back = back.filter(|p| p.id == id)?;
        turns.last.insert(back.id.clone(), turn);
        Some(back)
    }

    /// No write of `id` still on its way brings its file back.
    pub fn forget(&self, id: &str) {
        self.turns().gone.insert(id.to_string());
    }

    /// `id` is there after all: it is written as any other.
    pub fn recall(&self, id: &str) {
        self.turns().gone.remove(id);
    }

    /// The file of `id` taken away. One that stays is written as any other again.
    ///
    /// # Errors
    ///
    /// Why it is still there.
    pub fn remove(&self, id: &str) -> Result<(), String> {
        let Some(root) = &self.root else { return Ok(()) };
        let mut turns = self.turns();
        let file = format!("{FOLDER}/{id}.json");
        if !valid_id(id) || !Self::there(root, &file) {
            return Ok(());
        }
        root.remove_file(&file).map_err(|why| {
            turns.gone.remove(id);
            why.to_string()
        })
    }

    /// `putMedia`: a picture kept under `name`, which [`media_name`] gave it. One already there and whole is left as it is.
    ///
    /// # Errors
    ///
    /// Why it could not be.
    pub fn put_media(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let Some(root) = &self.root else { return Ok(()) };
        if self.intact(name) {
            return Ok(());
        }
        let _turn = self.turns();
        let file = format!("{MEDIA}/{name}");
        root.create_dir(MEDIA).and_then(|()| root.write(&file, bytes)).map_err(|why| why.to_string())
    }

    /// A picture's bytes; none for a name that is no picture's.
    pub fn media(&self, name: &str) -> Option<Vec<u8>> {
        let root = self.root.as_ref().filter(|_| valid_media(name))?;
        root.read(&format!("{MEDIA}/{name}")).ok()
    }

    /// `intact(name)`: it is there and is what its name says, so a damaged one is fetched or pinned again.
    pub fn intact(&self, name: &str) -> bool {
        let Some((_, extension)) = name.split_once('.') else { return false };
        let kept = self.media(name).filter(|bytes| (1..=LARGEST).contains(&bytes.len()));
        kept.is_some_and(|bytes| media_name(&bytes, extension).is_ok_and(|its| its == name))
    }
}

#[cfg(test)]
mod tests {
    use neue_core::present::present_model::Slide;
    use neue_profile::DataRoot;

    use super::*;

    fn folder() -> (tempfile::TempDir, DataRoot, Files) {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(dir.path()).expect("a data folder");
        (dir, root.clone(), Files::new(Some(root)))
    }

    fn named(id: &str, name: &str, updated_at: i64) -> Presentation {
        Presentation { updated_at, slides: vec![Slide::new("s")], ..Presentation::new(id, name) }
    }

    /// Kotlin's `ProfileArchiveTest.keepsTheLastDocumentIntactAndWritesOnlyOpaqueNames`.
    #[test]
    fn keeps_the_last_document_intact_and_writes_only_opaque_names() {
        let (_dir, root, files) = folder();
        files.write(&named("deck", "One", 1), 1).expect("written");
        let second = named("deck", "Two", 2);
        files.write(&second, 2).expect("written over");
        assert_eq!(*files.read_all().library[0], second);
        assert_eq!(root.list(FOLDER).expect("listed"), ["deck.json"]);
        let art = b"made-up picture".as_slice();
        let name = media_name(art, "PNG").expect("a name");
        assert_eq!(Some(name.as_str()), sha256::hex(art).get(..16).map(|hash| format!("{hash}.png")).as_deref());
        assert!(!valid_media(&format!("../{name}")) && valid_media(&name));
        files.put_media(&name, art).expect("kept");
        assert!(files.intact(&name) && files.media(&name).as_deref() == Some(art));
        root.write(&format!("{MEDIA}/{name}"), &vec![0; art.len()]).expect("damaged");
        assert!(!files.intact(&name) && !files.intact(&format!("../{name}")));
        files.put_media(&name, art).expect("mended");
        assert!(files.intact(&name));
        assert!(!valid_id("../foreign") && !valid_id("") && valid_id("pxy12dM8"));
        assert!(files.write(&named("../foreign", "X", 1), 3).is_err());
    }

    #[test]
    fn a_picture_s_name_is_only_ever_a_hash_and_a_plain_extension() {
        let extension =
            |of: &str| media_name(b"x", of).expect("a name").split_once('.').expect("two parts").1.to_string();
        assert_eq!((extension("JPEG"), extension(" ")), ("jpg".to_string(), "png".to_string()));
        for odd in ["a/b", "../x", "toolongext", "p ng"] {
            assert!(media_name(b"x", odd).is_err(), "{odd}");
        }
        for odd in ["0123456789abcde.png", "0123456789abcdeF.png", "0123456789abcdef", "0123456789abcdef.a.b"] {
            assert!(!valid_media(odd), "{odd}");
        }
    }

    #[test]
    fn an_older_write_never_lands_on_a_later_one_nor_brings_a_deleted_one_back() {
        let (_dir, _root, files) = folder();
        files.write(&named("p", "Later", 2), 7).expect("written");
        files.write(&named("p", "Earlier", 1), 6).expect("passed over");
        assert_eq!(files.read_all().library[0].name, "Later");
        files.forget("p");
        files.remove("p").expect("gone");
        files.write(&named("p", "On its way", 3), 9).expect("passed over");
        assert!(files.read_all().library.is_empty());
        files.remove("p").expect("one that is not there is gone");
    }

    #[test]
    fn a_file_it_cannot_read_is_said_left_alone_and_never_written_over() {
        let (_dir, root, files) = folder();
        root.create_dir(FOLDER).expect("made");
        for (name, text) in
            [("later.json", "[1]"), ("other.json", "{\"id\":\"else\",\"name\":\"Else\"}"), ("notes.txt", "")]
        {
            root.write(&format!("{FOLDER}/{name}"), text.as_bytes()).expect("written");
        }
        let read = files.read_all();
        assert!(read.library.is_empty());
        assert_eq!(read.unread, ["later.json", "other.json"]);
        assert!(files.write(&named("later", "Mine", 1), 1).expect_err("refused").contains("cannot be read"));
        assert_eq!(root.read("present/later.json").expect("read"), b"[1]");
    }

    #[test]
    fn a_file_of_nothing_is_none_and_is_written() {
        let (_dir, root, files) = folder();
        root.create_dir(FOLDER).expect("made");
        for (id, nothing) in [("a", ""), ("b", " \n"), ("c", "\0\0\0")] {
            root.write(&format!("{FOLDER}/{id}.json"), nothing.as_bytes()).expect("written");
            files.write(&named(id, "Mine", 1), 1).expect("written");
        }
        assert_eq!(files.read_all().library.len(), 3);
    }

    #[test]
    fn the_newest_comes_first() {
        let (_dir, _root, files) = folder();
        for (turn, (id, at)) in (1..).zip([("a", 5), ("b", 9), ("c", 7)]) {
            files.write(&named(id, id, at), turn).expect("written");
        }
        let ids: Vec<String> = files.read_all().library.iter().map(|p| p.id.clone()).collect();
        assert_eq!(ids, ["b", "c", "a"]);
    }
}
