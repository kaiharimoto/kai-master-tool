//! The conversations as they are kept (`AiFiles`' half of them in `:neue`): one file a conversation under `ai/sessions`,
//! whole each time it changes, the pictures shown in it under `ai/images`. A conversation is saved behind whatever is being
//! saved, one at a time and its newest last, so that an older turn is never written over a newer one; nothing runs while
//! nothing waits to be saved.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime};

use neue_core::ai::chat::{self, AiSession, ChatTurn, Image, Part, Role, SESSION_JSON};
use neue_core::ai::latest_writes::LatestWrites;
use neue_core::ai::memory::ai_memory;
use neue_core::kotlinx;
use neue_profile::{DataRoot, Refusal};
use sha1::{Digest, Sha1};

use crate::picture_files;

/// Where conversations are kept, in the data folder.
const FOLDER: &str = "ai/sessions";
/// How many pictures are kept ready to send.
const READY: usize = 24;

/// One conversation as the history lists it (`SessionSummary`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    /// Its id.
    pub id: String,
    /// Its title.
    pub title: String,
    /// When it last changed.
    pub updated_at: i64,
    /// Its mode.
    pub mode: String,
    /// How many times somebody spoke to Ai in it.
    pub messages: usize,
}

impl Summary {
    /// `SessionSummary.of(s)`.
    #[must_use]
    pub fn of(s: &AiSession) -> Self {
        Self {
            id: s.id.clone(),
            title: s.title.clone(),
            updated_at: s.updated_at,
            mode: s.mode.clone(),
            messages: s.turns.iter().filter(|t| t.role == Role::User && !t.is_tool_results()).count(),
        }
    }
}

/// The conversations of a data folder.
#[derive(Debug, Clone)]
pub struct Talks(Arc<Kept>);

#[derive(Debug)]
struct Kept {
    root: DataRoot,
    /// What waits to be written; none for a conversation that is to be deleted.
    saves: Mutex<LatestWrites<String, Option<AiSession>>>,
    over: Condvar,
    /// A picture's file and it in base64, the one used longest ago first.
    pictures: Mutex<Vec<(String, String)>>,
    /// Each file as it was last read or written: which it was, and what the history says of it.
    listed: Mutex<Vec<(String, Stamp, Option<Summary>)>>,
    unkept: Mutex<Unkept>,
    /// The app's log.
    log: OnceLock<fn(&str)>,
}

/// A conversation whose last save failed, told of once until one of its saves is kept again.
#[derive(Default)]
struct Unkept {
    of: Option<String>,
    /// Its title, and why.
    why: Option<(String, String)>,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl std::fmt::Debug for Unkept {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Unkept").field("why", &self.why).finish_non_exhaustive()
    }
}

/// A file's length and when it was written.
type Stamp = (u64, SystemTime);

fn held<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

fn name(id: &str) -> String {
    format!("{}.json", ai_memory::safe_id(id))
}

impl Talks {
    /// Those of `root`.
    #[must_use]
    pub fn new(root: DataRoot) -> Self {
        Self(Arc::new(Kept {
            root,
            saves: Mutex::default(),
            over: Condvar::new(),
            pictures: Mutex::default(),
            listed: Mutex::default(),
            unkept: Mutex::default(),
            log: OnceLock::new(),
        }))
    }

    /// These, a save that fails written in `log` where it fails: at a closing nobody asks for [`Talks::unkept`] any more.
    #[must_use]
    pub fn logged(self, log: fn(&str)) -> Self {
        let _ = self.0.log.set(log);
        self
    }

    /// Who is to look ([`Talks::unkept`]) when a save fails, for it is made on a thread of its own.
    pub fn wakes(&self, wake: Arc<dyn Fn() + Send + Sync>) {
        held(&self.0.unkept).wake = Some(wake);
    }

    /// The title of a conversation that could not be saved, and why, said once: what is on the disk is as it was.
    #[must_use]
    pub fn unkept(&self) -> Option<(String, String)> {
        held(&self.0.unkept).why.take()
    }

    /// `save(s)`: kept, behind whatever is being kept now.
    pub fn save(&self, session: &AiSession) {
        self.put(&session.id, Some(session.clone()));
    }

    /// `delete(id)`: the conversation and its pictures gone, after any save of it already on its way. Its crew's files are the
    /// crews' own to let go of ([`crate::crews::Crews::delete`]): a write may still wait there for the person.
    pub fn delete(&self, id: &str) {
        self.put(id, None);
    }

    fn put(&self, id: &str, what: Option<AiSession>) {
        if !held(&self.0.saves).put(id.to_string(), what) {
            return;
        }
        let kept = self.0.clone();
        let writing = thread::Builder::new().name("neue-ai-save".into()).spawn(move || kept.write_all());
        if writing.is_err() {
            // No thread to be had: it is written here and now, for a turn is never lost for that.
            self.0.write_all();
        }
    }

    /// Waits until everything put so far is on the disk.
    pub fn settle(&self) {
        let mut saves = held(&self.0.saves);
        while !saves.settled() {
            saves = self.0.over.wait(saves).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// [`Self::settle`] for the app that closes: `most` at the longest, for a disk that hangs never keeps the window open. Whether
    /// everything is on the disk.
    pub fn settle_within(&self, most: Duration) -> bool {
        let saves = held(&self.0.saves);
        let waited = self.0.over.wait_timeout_while(saves, most, |saves| !saves.settled());
        !waited.unwrap_or_else(PoisonError::into_inner).1.timed_out()
    }

    /// `forgetSaves()`: what waits to be saved is not saved after all.
    pub fn forget_saves(&self) {
        held(&self.0.saves).drop_all();
    }

    /// `stored(id)`: a kept conversation, its newest: one still on its way to the disk before the file.
    #[must_use]
    pub fn stored(&self, id: &str) -> Option<AiSession> {
        if let Some(pending) = held(&self.0.saves).pending(&id.to_string()) {
            return pending.clone();
        }
        self.0.read(&name(id))
    }

    /// Whether its file is there and does not read: not one that was deleted, nor one with a save on its way.
    #[must_use]
    pub fn unread(&self, id: &str) -> bool {
        !self.saving(id) && self.0.root.stamp(&format!("{FOLDER}/{}", name(id))).is_ok() && self.stored(id).is_none()
    }

    /// `saves.has(id)`: whether something said in the conversation is still on its way to the disk, so that its file is not the last of it.
    #[must_use]
    pub fn saving(&self, id: &str) -> bool {
        held(&self.0.saves).has(&id.to_string())
    }

    /// `summaries()`: every kept conversation as the history lists it, the newest first. A file is read once, and again only
    /// when it is another length than it was, or was written since.
    #[must_use]
    pub fn summaries(&self) -> Vec<Summary> {
        let mut out: Vec<Summary> = self.0.names().iter().filter_map(|name| self.0.summary(name)).collect();
        out.sort_by_key(|s| std::cmp::Reverse(s.updated_at));
        out
    }

    /// `sessionsForAi()`: the kept conversations Ai may read back, the newest first; the one way any reader of Ai's has.
    #[must_use]
    pub fn for_ai(&self) -> Vec<AiSession> {
        let names = self.0.names();
        let mut out: Vec<AiSession> =
            names.iter().filter_map(|name| self.0.read(name)).filter(chat::readable_by_ai).collect();
        out.sort_by_key(|s| std::cmp::Reverse(s.updated_at));
        out
    }

    /// `putImage(sessionId, bytes, mime, width, height)`: a picture the person showed, kept for the conversation under the
    /// name its own bytes give it, so that one shown twice is one file; and the part that names it.
    ///
    /// # Errors
    ///
    /// It could not be written.
    pub fn put_picture(
        &self,
        session: &str,
        bytes: &[u8],
        mime: &str,
        (width, height): (i32, i32),
    ) -> Result<Image, Refusal> {
        let mut name = String::new();
        for byte in Sha1::digest(bytes) {
            name += &format!("{byte:02x}");
        }
        let kind = match mime {
            "image/png" => "png",
            "image/webp" => "webp",
            "image/gif" => "gif",
            _ => "jpg",
        };
        let folder = format!("images/{}", ai_memory::safe_id(session));
        let file = format!("{folder}/{name}.{kind}");
        let root = &self.0.root;
        if root.size(&format!("ai/{file}")).is_err() {
            root.create_dir(&format!("ai/{folder}"))?;
            root.write(&format!("ai/{file}"), bytes)?;
        }
        Ok(Image { file, mime: mime.to_string(), width, height, data: None })
    }

    /// `hydrate(turns)`: `turns` with each picture's bytes put in, as a wire sends them; one whose file is gone is left
    /// without. They are never kept in a conversation.
    #[must_use]
    pub fn hydrated(&self, mut turns: Vec<ChatTurn>) -> Vec<ChatTurn> {
        for part in turns.iter_mut().flat_map(|turn| &mut turn.parts) {
            if let Part::Image(image) = part {
                image.data = self.0.picture(&image.file);
            }
        }
        turns
    }
}

impl Kept {
    fn write_all(&self) {
        loop {
            let next = held(&self.saves).take_next();
            let Some((id, what)) = next else {
                self.over.notify_all();
                return;
            };
            match what {
                Some(session) => self.write(&session),
                None => self.remove(&id),
            }
            held(&self.saves).written();
        }
    }

    fn write(&self, session: &AiSession) {
        let Ok(text) = kotlinx::encode(session, &SESSION_JSON) else {
            return self.failed(session, "it holds a number that no file can hold".to_string());
        };
        let name = name(&session.id);
        let written =
            self.root.create_dir(FOLDER).and_then(|()| self.root.write(&format!("{FOLDER}/{name}"), text.as_bytes()));
        match &written {
            Ok(()) => {
                let mut unkept = held(&self.unkept);
                if unkept.of.as_ref() == Some(&session.id) {
                    (unkept.of, unkept.why) = (None, None);
                }
            }
            Err(why) => self.failed(session, why.to_string()),
        }
        if let Ok(stamp) = written.and_then(|()| self.root.stamp(&format!("{FOLDER}/{name}"))) {
            self.list(&name, stamp, Some(Summary::of(session)));
        }
    }

    fn failed(&self, session: &AiSession, why: String) {
        let mut unkept = held(&self.unkept);
        if unkept.of.as_ref() == Some(&session.id) {
            return;
        }
        unkept.of = Some(session.id.clone());
        if let Some(log) = self.log.get() {
            log(&format!("a conversation could not be saved: {why}"));
        }
        unkept.why = Some((session.title.clone(), why));
        let wake = unkept.wake.clone();
        drop(unkept);
        if let Some(wake) = wake {
            wake();
        }
    }

    fn remove(&self, id: &str) {
        let _ = self.root.remove_file(&format!("{FOLDER}/{}", name(id)));
        held(&self.listed).retain(|(n, _, _)| *n != name(id));
        for file in self.root.files_and_halves(&format!("ai/images/{}", ai_memory::safe_id(id))).unwrap_or_default() {
            let _ = self.root.remove_file(&file);
        }
    }

    fn names(&self) -> Vec<String> {
        let mut names = self.root.list(FOLDER).unwrap_or_default();
        names.retain(|n| n.strip_suffix(".json").is_some_and(|stem| !stem.is_empty() && !stem.starts_with('.')));
        names
    }

    fn read(&self, name: &str) -> Option<AiSession> {
        let bytes = self.root.read(&format!("{FOLDER}/{name}")).ok()?;
        kotlinx::decode(&String::from_utf8(bytes).ok()?, &SESSION_JSON).ok()
    }

    fn summary(&self, name: &str) -> Option<Summary> {
        let stamp = self.root.stamp(&format!("{FOLDER}/{name}")).ok()?;
        if let Some((_, _, known)) = held(&self.listed).iter().find(|(n, s, _)| n == name && *s == stamp) {
            return known.clone();
        }
        let read = self.read(name).as_ref().map(Summary::of);
        self.list(name, stamp, read.clone());
        read
    }

    fn list(&self, name: &str, stamp: Stamp, what: Option<Summary>) {
        let mut listed = held(&self.listed);
        listed.retain(|(n, _, _)| n != name);
        listed.push((name.to_string(), stamp, what));
    }

    /// Where a picture is, by its name in a conversation: a file inside the pictures' own folder, wherever a link leads.
    fn pictures_own(&self, file: &str) -> Option<String> {
        let relative = format!("ai/images/{}", file.strip_prefix("images/")?);
        picture_files::of_conversation(&self.root.file_path("ai").ok()?, file).map(|_| relative)
    }

    fn picture(&self, file: &str) -> Option<String> {
        let mut ready = held(&self.pictures);
        let known = ready.iter().position(|(f, _)| f == file).map(|at| ready.remove(at));
        let found = match known {
            Some(found) => found,
            None => (file.to_string(), base64(&self.root.read(&self.pictures_own(file)?).ok()?)),
        };
        let data = found.1.clone();
        if ready.len() == READY {
            ready.remove(0);
        }
        ready.push(found);
        Some(data)
    }
}

/// Java's `Base64.getEncoder()`.
fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let whole = three.iter().fold(0u32, |all, b| all << 8 | u32::from(*b)) << (8 * (3 - three.len()));
        for n in 0..4 {
            let letter = LETTERS[usize::try_from(whole >> (18 - 6 * n) & 63).unwrap_or(0)];
            out.push(if n <= three.len() { char::from(letter) } else { '=' });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::{AiSession, DataRoot, READY, SESSION_JSON, Talks, base64, held, kotlinx};

    #[test]
    fn so_many_pictures_are_kept_ready_and_no_more() {
        let folder = DataRoot::scratch().expect("a folder");
        let talks = Talks::new(folder.root().clone());
        let shown: Vec<String> = (0..READY + 3)
            .map(|n| {
                talks.put_picture("t", &[u8::try_from(n).expect("a few")], "image/png", (1, 1)).expect("kept").file
            })
            .collect();
        for file in shown.iter().chain([&shown[3]]).chain(&shown[READY..]) {
            assert!(talks.0.picture(file).is_some());
        }
        let ready = held(&talks.0.pictures);
        assert_eq!(
            (ready.len(), ready[0].0.as_str()),
            (READY, shown[4].as_str()),
            "the one used longest ago goes first"
        );
    }

    /// B1097: a conversation that cannot be written stays on the disk as it was, and that is said once.
    #[test]
    fn a_save_that_fails_is_said_and_writes_nothing() {
        let folder = DataRoot::scratch().expect("a folder");
        let talks = Talks::new(folder.root().clone());
        let said = |number: &str| {
            let text = format!(
                r#"{{"id":"t","title":"A talk","createdAt":1,"updatedAt":2,"turns":[{{"role":"ASSISTANT","parts":[{{"type":"tool_use","id":"c","name":"calculate","input":{{"n":{number}}}}}]}}]}}"#
            );
            let session: AiSession = kotlinx::decode(&text, &SESSION_JSON).expect("a conversation");
            talks.save(&session);
            talks.settle();
            folder.root().read("ai/sessions/t.json").expect("a file")
        };
        // Who is to look is woken: the save is made on a thread of its own, after the last word of the answer.
        let woken = Arc::new(AtomicUsize::new(0));
        let of = woken.clone();
        talks.wakes(Arc::new(move || _ = of.fetch_add(1, Ordering::SeqCst)));
        let kept = said("7");
        assert_eq!((talks.unkept(), woken.load(Ordering::SeqCst)), (None, 0));
        assert_eq!(said("1e400"), kept);
        assert_eq!(woken.load(Ordering::SeqCst), 1);
        assert_eq!(talks.unkept().map(|(title, _)| title).as_deref(), Some("A talk"));
        assert_eq!((said("1e400"), talks.unkept()), (kept.clone(), None), "said once");
        assert_ne!(said("8"), kept);
        said("1e400");
        assert!(talks.unkept().is_some());
    }

    #[test]
    fn one_on_its_way_to_the_disk_is_told_from_one_that_is_there() {
        let folder = DataRoot::scratch().expect("a folder");
        let talks = Talks::new(folder.root().clone());
        // As while a disk is slow: put, and its writer not come to it yet.
        held(&talks.0.saves).put("t".into(), Some(AiSession::new("t")));
        assert!(talks.saving("t") && !talks.saving("another"));
        talks.0.write_all();
        assert!(!talks.saving("t"));
        assert!(folder.root().read("ai/sessions/t.json").is_ok());
    }

    #[test]
    fn bytes_are_written_as_java_writes_them() {
        for (bytes, wanted) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg==")] {
            assert_eq!(base64(bytes.as_bytes()), wanted);
        }
        assert_eq!(base64(&[0xfb, 0xff, 0xfe]), "+//+");
    }
}
