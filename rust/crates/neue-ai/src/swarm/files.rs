//! Heavy Swarm's files on the desk (`SwarmFiles.kt`): the desk's one hold on its campaigns, its own id, the one way into the
//! deck's guide book, and a campaign from a backup paused. A journal's or a log's line goes in through
//! [`Files::append_line`](crate::remote::Files::append_line).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::ai::swarm::campaign_log::{self, CampaignEntry, kinds};
use neue_core::ai::swarm::swarm_book::{self, Step};
use neue_core::ai::swarm::swarm_paths;
use neue_core::kotlin;
use neue_profile::DataRoot;
use neue_profile::lock::{self, Hold};

use super::Swarms;
use crate::crews::uuid;
use crate::remote::{Files, kept};

/// `RESTORED`: why a campaign from a backup is paused.
pub const RESTORED: &str = "restored from a backup: press Go on to run it again";

/// This process's holds, kept for its life: a lock file opened a second time and closed would let the first one go.
static HELD: Mutex<BTreeMap<PathBuf, Hold>> = Mutex::new(BTreeMap::new());

fn holds() -> MutexGuard<'static, BTreeMap<PathBuf, Hold>> {
    HELD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `lockDesk(swarm/desk.lock)`: whether this process runs the desk's campaigns; not, when another one does, or when the folder
/// takes no lock.
#[must_use]
pub fn lock_desk(root: &DataRoot) -> bool {
    let folder = format!("ai/{}", swarm_paths::ROOT);
    if root.create_dir(&folder).is_err() {
        return false;
    }
    let Ok(path) = root.file_path(&format!("{folder}/desk.lock")) else { return false };
    let mut all = holds();
    if all.contains_key(&path) {
        return true;
    }
    match lock::take(&path, Duration::ZERO) {
        Ok(Some(hold)) => {
            all.insert(path, hold);
            true
        }
        Ok(None) | Err(_) => false,
    }
}

/// `deskId(root)`: this desk's id for Heavy Swarm (`swarm/desk-id`), never synced or backed up: a campaign made on another desk,
/// or brought here in a copied folder, is paused at launch rather than run.
///
/// # Errors
///
/// It has none, and none could be made.
pub fn desk_id(files: &dyn Files) -> Result<String, String> {
    let path = format!("{}/desk-id", swarm_paths::ROOT);
    // One that does not read is still this desk's: a new one in its place would pause every campaign as another desk's.
    let own = kept(files, &path)?.map(|id| kotlin::trim(&id).to_string());
    if let Some(id) = own.filter(|id| (8..=64).contains(&kotlin::length(id))) {
        return Ok(id);
    }
    let id = format!("desk-{}", &uuid()?[..12]);
    files.write(&path, Some(&id)).map(|()| id)
}

/// `pauseRestored(root, campaign)`: a campaign restored from a backup, paused by a line of its log: it waits for the person's Go
/// on. Whether it had a log to pause.
///
/// # Errors
///
/// The log is there and does not read, or the line could not be written: it is not paused, and must not run.
pub fn pause_restored(files: &dyn Files, campaign: &str, now: i64) -> Result<bool, String> {
    let path = swarm_paths::log(campaign);
    let Some(text) = kept(files, &path)? else { return Ok(false) };
    let n = campaign_log::next(&campaign_log::read(Some(&text)));
    let paused = CampaignEntry { why: RESTORED.to_string(), ..super::campaigns::entry(n, now, kinds::PAUSED) };
    let line = campaign_log::line(&paused).map_err(|why| why.what)?;
    files.append_line(&path, &line).map(|()| true)
}

impl Swarms {
    /// `intoBook(deck, title, what, put)`: a chapter put into the deck's guide book, under the book's lock: a book this build
    /// cannot read is left as it is and said in the diagnostic log, and one that already says it is not written.
    pub(super) fn write_book(&self, deck: &str, title: &str, what: &str, put: &dyn Fn(GuideBook) -> GuideBook) -> Step {
        let (files, home) = (&self.0.files, &self.0.home);
        let path = guide_book::path(deck);
        let mut step = Step::Same;
        home.with_book(deck, &mut || {
            // One that is not there and one that could not be read are told apart: reading says nothing of both.
            let there = files.size(&path).is_some();
            step = match swarm_book::place(files.read(&path).as_deref(), title, there, put) {
                Ok(step) => step,
                Err(why) => {
                    home.note(&format!("{what} not written: {}", why.what));
                    Step::Same
                }
            };
            if let Step::Write(text) = &step
                && let Err(why) = files.write(&path, Some(text))
            {
                home.note(&format!("{what} not written: {why}"));
                step = Step::Same;
            }
        });
        match &step {
            Step::Unreadable(why) => home.note(&format!("{what} not written: {why}")),
            Step::Write(_) => home.book_changed(),
            Step::Same => {}
        }
        step
    }
}
