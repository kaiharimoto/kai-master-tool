//! Where takes are kept (`TakeLibrary`'s files): `present/<presentation>/takes/<take>/` in the data folder, this device's own,
//! never synced and never in a backup (`TakePaths.syncs`).

use std::collections::HashSet;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use neue_core::present::present_codec;
use neue_core::present::present_model::Presentation;
use neue_core::present::record::take::{self, Take};
use neue_core::present::record::{take_paths, wav};
use neue_profile::DataRoot;

/// What a take's video is called until it is whole.
pub const HALF: &str = "rendering.part";

/// How many bytes a disk has left; none when it does not say.
pub type Room = Arc<dyn Fn() -> Option<u64> + Send + Sync>;

/// The takes of a data folder. Every clone is the same store.
#[derive(Clone)]
pub struct Store {
    root: DataRoot,
    /// How much room there is, where the disk itself is not asked.
    room: Option<Room>,
    /// Takes written as finished, or taken away: an earlier word of them still on its way is not written after that.
    over: Arc<Mutex<HashSet<String>>>,
}

fn said(why: impl std::fmt::Display) -> String {
    why.to_string()
}

impl Store {
    /// The takes in `root`.
    #[must_use]
    pub fn new(root: DataRoot) -> Self {
        Self { root, room: None, over: Arc::default() }
    }

    /// The same, on a disk with as much room as `room` says.
    #[must_use]
    pub fn on(self, room: Room) -> Self {
        Self { room: Some(room), ..self }
    }

    fn over(&self) -> MutexGuard<'_, HashSet<String>> {
        self.over.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn folder(presentation: &str, id: &str) -> String {
        format!("present/{}", take_paths::folder(presentation, id))
    }

    fn all(presentation: &str) -> String {
        format!("present/{presentation}/{}", take_paths::FOLDER)
    }

    /// Where `file` of a take is.
    ///
    /// # Errors
    ///
    /// A place outside the data folder.
    pub fn place(&self, presentation: &str, id: &str, file: &str) -> Result<PathBuf, String> {
        self.root.file_path(&format!("{}/{file}", Self::folder(presentation, id))).map_err(said)
    }

    /// The same for who writes it there, and asked for once more before it has its name.
    ///
    /// # Errors
    ///
    /// As [`Self::place`]'s; or the folder is on a share that cannot be written to now.
    pub fn to_write(&self, presentation: &str, id: &str, file: &str) -> Result<PathBuf, String> {
        self.root.file_to_write(&format!("{}/{file}", Self::folder(presentation, id))).map_err(said)
    }

    /// The folder of a take, made, with the presentation frozen in it as it is now.
    ///
    /// # Errors
    ///
    /// Why it could not be.
    pub fn begin(&self, p: &Presentation, id: &str) -> Result<(), String> {
        let folder = Self::folder(&p.id, id);
        let text = present_codec::encode(p).map_err(|_| "The presentation does not write.")?;
        self.root.create_dir(&folder).map_err(said)?;
        self.root.write(&format!("{folder}/{}", Take::PRESENTATION), text.as_bytes()).map_err(said)
    }

    /// `write(take)`. One not finished is passed over once the same take was written finished, or was taken away.
    ///
    /// # Errors
    ///
    /// Why it could not be.
    pub fn write(&self, take: &Take) -> Result<(), String> {
        let mut over = self.over();
        if over.contains(&take.id) && !take.finished {
            return Ok(());
        }
        let text = take::encode(take).map_err(|_| "The take does not write.")?;
        let file = format!("{}/{}", Self::folder(&take.presentation_id, &take.id), Take::FILE);
        self.root.write(&file, text.as_bytes()).map_err(said)?;
        if take.finished {
            over.insert(take.id.clone());
        }
        Ok(())
    }

    /// `readAll`: a presentation's takes, the newest first. What does not read is passed over.
    #[must_use]
    pub fn of(&self, presentation: &str) -> Vec<Take> {
        let folder = Self::all(presentation);
        let read = |id: String| {
            let text = String::from_utf8(self.root.read(&format!("{folder}/{id}/{}", Take::FILE)).ok()?).ok()?;
            // Its folder says which it is and whose: a take copied by hand is found where it stands.
            Some(Take { id, presentation_id: presentation.to_string(), ..take::decode(Some(&text))? })
        };
        let mut takes: Vec<Take> = self.root.list(&folder).unwrap_or_default().into_iter().filter_map(read).collect();
        takes.sort_by_key(|take| std::cmp::Reverse(take.started_at));
        takes
    }

    /// The presentation as it was when `take` began.
    #[must_use]
    pub fn frozen(&self, take: &Take) -> Option<Presentation> {
        let file = format!("{}/{}", Self::folder(&take.presentation_id, &take.id), Take::PRESENTATION);
        let text = String::from_utf8(self.root.read(&file).ok()?).ok()?;
        present_codec::decode(Some(&text))
    }

    /// How large a file of a take is; none when it is not there.
    #[must_use]
    pub fn size_of(&self, take: &Take, file: &str) -> Option<u64> {
        self.root.size(&format!("{}/{file}", Self::folder(&take.presentation_id, &take.id))).ok()
    }

    /// Whether a take's sound holds any.
    #[must_use]
    pub fn sounds(&self, take: &Take) -> bool {
        self.size_of(take, Take::AUDIO).is_some_and(|size| size > wav::HEADER as u64)
    }

    /// `size(take)`: the room it takes.
    #[must_use]
    pub fn size(&self, take: &Take) -> u64 {
        let files = self.root.files(&Self::folder(&take.presentation_id, &take.id)).unwrap_or_default();
        files.iter().filter_map(|file| self.root.size(file).ok()).sum()
    }

    /// `video(take)`: the name of the video last rendered from it, when it is there. The take's file says which, and a file's
    /// word is not to be opened as anything: a plain name in the take's own folder, and a video by its kind.
    #[must_use]
    pub fn video(&self, take: &Take) -> Option<String> {
        let name = take.rendered.as_ref()?;
        let kind = name.rsplit_once('.').map(|(_, kind)| kind);
        let video = !name.contains(['/', '\\']) && matches!(kind, Some("mp4" | "webm"));
        video.then(|| self.size_of(take, name))?.map(|_| name.clone())
    }

    /// Where a take's files are.
    ///
    /// # Errors
    ///
    /// A place outside the data folder.
    pub fn folder_of(&self, take: &Take) -> Result<PathBuf, String> {
        self.root.file_path(&Self::folder(&take.presentation_id, &take.id)).map_err(said)
    }

    /// The takes the app ended on while they recorded, no video made of them and not offered before, the newest first; from now
    /// on they are offered.
    #[must_use]
    pub fn cut_off(&self) -> Vec<Take> {
        const OFFERED: &str = "offered";
        let mut cut = Vec::new();
        for presentation in self.root.list("present").unwrap_or_default() {
            for id in self.root.list(&Self::all(&presentation)).unwrap_or_default() {
                // Nor is a video it was in the middle of one.
                let _ = self.root.remove_file(&format!("{}/{HALF}", Self::folder(&presentation, &id)));
            }
            for take in self.of(&presentation).into_iter().filter(|take| !take.finished && take.rendered.is_none()) {
                let mark = format!("{}/{OFFERED}", Self::folder(&presentation, &take.id));
                if self.root.size(&mark).is_err() && self.root.write(&mark, b"").is_ok() {
                    cut.push(take);
                }
            }
        }
        cut.sort_by_key(|take| std::cmp::Reverse(take.started_at));
        cut
    }

    /// `delete(take)`: its folder and all in it.
    ///
    /// # Errors
    ///
    /// Why it is still there.
    pub fn delete(&self, presentation: &str, id: &str) -> Result<(), String> {
        self.over().insert(id.to_string());
        self.gone(&Self::folder(presentation, id))
    }

    /// `deleteAll(presentationId)`: every take of a presentation that is no more.
    ///
    /// # Errors
    ///
    /// Why some are still there.
    pub fn delete_all(&self, presentation: &str) -> Result<(), String> {
        let folder = Self::all(presentation);
        self.over().extend(self.root.list(&folder).unwrap_or_default());
        self.gone(&folder)
    }

    fn gone(&self, folder: &str) -> Result<(), String> {
        let path = self.root.file_to_write(folder).map_err(said)?;
        match std::fs::remove_dir_all(path) {
            Err(why) if why.kind() != io::ErrorKind::NotFound => Err(said(why)),
            _ => Ok(()),
        }
    }

    /// How many bytes the disk takes are kept on has left; none when it does not say.
    #[must_use]
    pub fn room(&self) -> Option<u64> {
        if let Some(room) = &self.room {
            return room();
        }
        fs4::available_space(self.root.file_path("present").ok().filter(|path| path.is_dir())?).ok()
    }
}
