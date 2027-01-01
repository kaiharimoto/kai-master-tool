//! Crews that ended long ago cleared, and one line kept of each (B814; what may go is judged by
//! [`neue_core::ai::crew::crew_clearing`]). It deletes for good, so:
//!
//! - The line is on the disk, and read back, before anything goes. Of a crew its agents' conversations go first, then its history, and
//!   its log last: ended in the middle, the next look finds the log and clears the rest.
//! - Nothing opens a conversation's crew while its files go. One that is open stays.
//! - No clock hurries it (B1787): a crew goes once this device has counted thirty days since it saw that only its age keeps it.
//! - Only what is named goes: `log-….jsonl`, `<task>/session.json` and the crew's file of history. All else in the folder stays.
//! - A history goes here too once any device's line says that its crew was cleared, so that none comes back from a device that still had
//!   it.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use neue_core::ai::crew::crew_clearing::{
    self as core, Around, EndedCrew, Had, LOOKS, Logged, Looks, Stays, Unit, UnitCrew, Writes,
};
use neue_core::ai::crew::{crew_history, crew_log, crew_review};
use neue_core::ai::memory::ai_memory::safe_id;
use neue_core::ai::swarm::swarm_paths;
use neue_core::kotlin;
use neue_net::live::Stop;

use super::agent::TRANSCRIPT;
use super::running::{Crews, held, is_log};
use crate::remote::{Files, kept};
use crate::swarm::PREFIX;

/// What a look did.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cleared {
    /// How many crews were cleared.
    pub crews: usize,
    /// How many stay that are not merely recent, by why.
    pub stay: BTreeMap<Stays, usize>,
    /// Why it broke off, where it did: what was not cleared is as it was.
    pub broke: Option<String>,
}

impl Cleared {
    fn stays(&mut self, why: Stays) {
        if !matches!(why, Stays::Recent | Stays::Open) {
            *self.stay.entry(why).or_default() += 1;
        }
    }
}

/// Said where there is more to do with a file than can be done now.
const UNREAD: &str = "a list of the crews cleared does not read";

/// How long after a start the first look is, and how long after one it is asked again whether a day has gone.
const SOON: Duration = Duration::from_mins(10);
const AGAIN: Duration = Duration::from_hours(1);

impl Crews {
    /// Looks once a day from now on, while the app runs and Ai is on. `began` is as [`Self::clear_old`] is told it. The switched app
    /// alone asks it.
    pub fn start_clearing(&self, began: impl Fn() -> Option<i64> + Send + 'static) {
        let shared = Arc::downgrade(&self.0);
        let looks = thread::Builder::new().name("neue-crews-clearing".into()).spawn(move || {
            thread::sleep(SOON);
            while let Some(shared) = shared.upgrade() {
                let crews = Self(shared);
                if crews.0.app.prefs().enabled {
                    crews.clear_old(began(), &Stop::new());
                }
                drop(crews);
                thread::sleep(AGAIN);
            }
        });
        if let Err(why) = looks {
            self.0.app.event(&format!("crews: old ones are not cleared in this run: {why}"));
        }
    }

    /// The day's look: every crew that may be cleared is. None when it is not time for one. `began` is when this app first started
    /// over the Kotlin app's data, where it did. It reads and deletes files, so it is never asked on the window's thread.
    pub fn clear_old(&self, began: Option<i64>, stop: &Stop) -> Option<Cleared> {
        let files = &*self.0.files;
        let now = self.now();
        let looks = match kept(files, LOOKS) {
            Ok(Some(text)) => Looks::read(&text)?,
            Ok(None) => {
                let whose = super::uuid().ok()?.replace('-', "");
                let first = Looks {
                    since: now,
                    looked: now,
                    whose: whose[..12].to_string(),
                    told: false,
                    counted: 0,
                    highest: now,
                    had: Vec::new(),
                };
                let _ = files.write(LOOKS, Some(&first.words()));
                return None;
            }
            Err(_) => return None,
        };
        let (mut looks, may) = looks.next(now, began)?;
        // Where the look cannot be kept, the next would not know of it.
        files.write(LOOKS, Some(&looks.words())).ok()?;
        if safe_id(&looks.whose) != looks.whose || looks.whose.is_empty() {
            return None;
        }
        let (had, era) = (looks.had.clone(), self.0.era.load(Ordering::SeqCst));
        let done = self.clear(&mut looks, may, now, stop);
        let tells = done.crews > 0 && !looks.told;
        looks.told |= tells;
        // Lost, the crews noted now are noted tomorrow, and stay a day longer. Over a folder put back in the meantime it is not written.
        if (tells || looks.had != had) && self.0.era.load(Ordering::SeqCst) == era {
            let _ = files.write(LOOKS, Some(&looks.words()));
        }
        if tells {
            let (n, s) = (done.crews, if done.crews == 1 { "" } else { "s" });
            self.0.app.note(&format!(
                "{n} finished swarm{s} older than 30 days {}: one line of each is kept.",
                if n == 1 { "was cleared" } else { "were cleared" }
            ));
        }
        if !may {
            return None;
        }
        if done != Cleared::default() {
            let stay: Vec<String> = done.stay.iter().map(|(why, n)| format!("{n} {why:?}")).collect();
            let broke = done.broke.as_ref().map(|why| format!(", broken off: {why}")).unwrap_or_default();
            self.0.app.event(&format!("crews: {} cleared, stay: {}{broke}", done.crews, stay.join(", ")));
        }
        Some(done)
    }

    /// Every crew counted, and where it `may` be, each that has had its days cleared.
    fn clear(&self, looks: &mut Looks, may: bool, now: i64, stop: &Stop) -> Cleared {
        let whose = &looks.whose.clone();
        let into = &core::file(whose, now);
        let files = &*self.0.files;
        let era = self.0.era.load(Ordering::SeqCst);
        let mut done = Cleared::default();
        // This device's own lines alone: what a file of another's says of a crew here never stands in for the line of ours (hunt/ai).
        let mut known = match lines(files, |name| core::is_of(name, whose)) {
            Ok(lines) => lines,
            Err(why) => return Cleared { broke: Some(why), ..done },
        };
        let units = units(files);
        let mut folders = files.list(crew_log::FOLDER);
        folders.sort_unstable();
        // A folder that is there no more is counted no more.
        looks.had.retain(|had| folders.iter().any(|folder| is_in(had, folder)));
        for folder in folders {
            if stop.stopped() || self.0.era.load(Ordering::SeqCst) != era {
                break;
            }
            // What is still to be written of a crew that was let go of is on the disk before its log is read.
            self.settle();
            let is_open = || held(&self.0.open).keys().any(|conversation| safe_id(conversation) == folder);
            let (_, judged, had) = judged(files, &folder, is_open(), &units, looks, now);
            looks.had.retain(|one| !is_in(one, &folder));
            looks.had.extend(had);
            if !may || judged.iter().all(|(_, one)| one.is_err()) {
                judged.iter().filter_map(|(_, one)| one.as_ref().err()).for_each(|why| done.stays(*why));
                continue;
            }
            // Read again and held until its files are gone: a crew is opened under this, and read from its latest log.
            let open = held(&self.0.open);
            let is_open = open.keys().any(|conversation| safe_id(conversation) == folder);
            let (logs, judged, _) = self::judged(files, &folder, is_open, &units, looks, now);
            let mut stays: BTreeSet<String> = BTreeSet::new();
            for (run, _) in judged.iter().filter(|(_, one)| one.is_err()) {
                let log = logs.iter().find(|log| log.run == *run).and_then(|log| log.text.as_deref());
                stays.extend(crew_log::read(log.unwrap_or_default()).into_iter().map(|e| safe_id(&e.from)));
            }
            for (_, one) in judged {
                match one {
                    Ok(crew) => match goes(files, into, &crew, &stays, &mut known) {
                        Ok(()) => done.crews += 1,
                        Err(why) => {
                            done.broke = Some(why);
                            return done;
                        }
                    },
                    Err(why) => done.stays(why),
                }
            }
        }
        if !may {
            return done;
        }
        // What another device cleared, or a device that had not heard of it sent again.
        for crew in every(files) {
            let (folder, run) = (core::folder_of(&crew.conversation), safe_id(&crew.run));
            let log = format!("{}/{folder}/{run}.jsonl", crew_log::FOLDER);
            if files.is_none(&log) && !stop.stopped() && self.0.era.load(Ordering::SeqCst) == era {
                let _ = forget_history(files, &crew);
            }
        }
        done
    }

    /// Whether a crew of `conversation` that ran under a profile was cleared, by any device's line of it. A list that does not read may hold one.
    pub(super) fn has_cleared_a_run(&self, conversation: &str) -> bool {
        let of = core::folder_of(conversation);
        lines(&*self.0.files, core::is_file)
            .map_or(true, |all| all.iter().any(|crew| crew.conversation == of && !kotlin::is_blank(&crew.profile)))
    }

    /// The crews of `conversation` that were cleared, by the lines kept of them, the earliest first.
    #[must_use]
    pub fn cleared(&self, conversation: &str) -> Vec<EndedCrew> {
        let of = core::folder_of(conversation);
        let mut out = every(&*self.0.files);
        out.retain(|crew| crew.conversation == of);
        out.sort_by_key(|crew| crew.began);
        out
    }
}

/// Each unit of Heavy Swarm's by the folder of a crew it ran in, with its campaign.
type Units = HashMap<String, (String, UnitCrew)>;

/// Every campaign's units: their logs, journals and drafts are read once a look.
fn units(files: &dyn Files) -> Units {
    let mut out = Units::new();
    for id in files.list(swarm_paths::ROOT) {
        let folder = swarm_paths::drafts(&id);
        let draft = |name: String| {
            let name = name.strip_suffix(".json")?.to_string();
            let text = files.read(&swarm_paths::draft(&id, &name));
            Some((name, text))
        };
        let of = core::Campaigned {
            log: files.read(&swarm_paths::log(&id)),
            drafts: files.list(&folder).into_iter().filter_map(draft).collect(),
            journal: kept(files, &swarm_paths::journal(&id)).ok().map(Option::unwrap_or_default),
        };
        for (folder, mut crew) in core::units(&of) {
            // Of two campaigns that both name it, nobody knows whose it is.
            if out.contains_key(&folder) {
                crew.stays = Some(Stays::Campaign);
            }
            out.insert(folder, (id.clone(), crew));
        }
    }
    out
}

/// How a unit stands, its drafts read again, and the times they were written at, as one number.
fn unit(files: &dyn Files, of: Option<&(String, UnitCrew)>, now: i64) -> (Unit, i64) {
    let Some((campaign, crew)) = of else { return (core::unit(None, &[], now), 0) };
    let draft = |id: &String| {
        let path = swarm_paths::draft(campaign, id);
        Some((files.read(&path)?, files.changed(&path)?))
    };
    let drafts: Vec<Option<(String, i64)>> = crew.drafts.iter().map(draft).collect();
    let written = drafts.iter().flatten().fold(crew.last, |all, (_, at)| all.wrapping_add(*at));
    (core::unit(Some(crew), &drafts, now), written)
}

/// A log's name, and what is judged of its crew.
type Judged = (String, Result<EndedCrew, Stays>);

/// Whether a crew that is counted is of a conversation's `folder`.
fn is_in(had: &Had, folder: &str) -> bool {
    had.id.strip_prefix(folder).is_some_and(|rest| rest.starts_with('/'))
}

/// The logs in a conversation's `folder`, the judgment of each, and which of them are counted from this look on.
fn judged(
    files: &dyn Files,
    folder: &str,
    open: bool,
    units: &Units,
    looks: &Looks,
    now: i64,
) -> (Vec<Logged>, Vec<Judged>, Vec<Had>) {
    let at = format!("{}/{folder}", crew_log::FOLDER);
    let names = files.list(&at);
    let log = |name: &String| {
        let began = is_log(name)?;
        let run = name.strip_suffix(".jsonl")?.to_string();
        Some(Logged { run, began, text: files.read(&format!("{at}/{name}")) })
    };
    let logs: Vec<Logged> = names.iter().filter_map(log).collect();
    let record = crew_review::path(folder);
    let there = names.iter().any(|name| record.ends_with(&format!("/{name}")));
    let writes = match files.read(&record) {
        Some(text) => Writes::Read(text, files.changed(&record)),
        None if there || !files.is_none(&record) => Writes::Unread,
        None => Writes::None,
    };
    let (unit, drafted) =
        if folder.starts_with(PREFIX) { unit(files, units.get(folder), now) } else { (Unit::None, 0) };
    let decided = if let Writes::Read(_, Some(at)) = &writes { drafted.wrapping_add(*at) } else { drafted };
    let had = |run: &str| {
        let text = logs.iter().find(|log| log.run == run).and_then(|log| log.text.as_deref()).unwrap_or_default();
        Had { id: core::id(folder, run), said: i64::try_from(text.len()).unwrap_or(0), decided, from: 0 }
    };
    let thirty = logs.iter().filter(|log| looks.long(&had(&log.run))).map(|log| log.run.clone()).collect();
    let around = Around { open, writes, unit, long: thirty };
    let judged = core::judge(folder, &logs, &around, now);
    let counted = judged
        .iter()
        .filter_map(|(run, one)| looks.note(&had(run), one.as_ref().map(|_| ()).map_err(|why| *why)))
        .collect();
    (logs, judged, counted)
}

/// Every line of the files `of` takes by their names, each crew once.
///
/// # Errors
///
/// One of them is there and does not read.
fn lines(files: &dyn Files, of: impl Fn(&str) -> bool) -> Result<Vec<EndedCrew>, String> {
    let mut texts = Vec::new();
    for name in files.list(crew_history::FOLDER).into_iter().filter(|name| of(name)) {
        texts.extend(kept(files, &format!("{}/{name}", crew_history::FOLDER)).map_err(|_| UNREAD.to_string())?);
    }
    Ok(core::all(texts.iter().map(String::as_str)))
}

/// Every line kept, of every device's, but for a file that does not read.
fn every(files: &dyn Files) -> Vec<EndedCrew> {
    let names = files.list(crew_history::FOLDER).into_iter().filter(|name| core::is_file(name));
    let texts: Vec<String> = names.filter_map(|name| files.read(&format!("{}/{name}", crew_history::FOLDER))).collect();
    core::all(texts.iter().map(String::as_str))
}

/// One crew cleared: its line in `into` first, then what is deleted of it, its log last. A transcript of a task that one of the crews
/// that stay names too is that one's.
fn goes(
    files: &dyn Files,
    into: &str,
    crew: &EndedCrew,
    stays: &BTreeSet<String>,
    known: &mut Vec<EndedCrew>,
) -> Result<(), String> {
    if !known.contains(crew) {
        let line = core::line_of(crew).map_err(|why| why.what)?;
        files.append_line(into, &format!("{line}\n"))?;
        let there = kept(files, into)?.unwrap_or_default();
        if !core::read(&there).iter().any(|one| one == crew) {
            return Err("the line of a crew did not read back as it was written".to_string());
        }
        known.push(crew.clone());
    }
    let at = format!("{}/{}", crew_log::FOLDER, crew.conversation);
    for task in crew.tasks.iter().map(|task| safe_id(&task.id)).filter(|task| !stays.contains(task)) {
        let folder = format!("{at}/{task}");
        files.write(&format!("{folder}/{TRANSCRIPT}"), None)?;
        files.remove_empty(&folder);
    }
    forget_history(files, crew)?;
    files.write(&format!("{at}/{}.jsonl", crew.run), None)
}

/// A crew's file of history gone, and its conversation's folder with it when it was the last.
fn forget_history(files: &dyn Files, crew: &EndedCrew) -> Result<(), String> {
    let path = crew_history::path(&crew.conversation, &crew.run);
    if files.is_none(&path) {
        return Ok(());
    }
    files.write(&path, None)?;
    files.remove_empty(&crew_history::dir(&crew.conversation));
    Ok(())
}
