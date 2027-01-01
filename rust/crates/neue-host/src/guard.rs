//! The memory guard on the desk (`perf/MemoryGuardRunner.kt`, `docs/PERFORMANCE.md` §1; what it decides is
//! [`neue_core::perf::memory_guard`]'s). Once a minute it is told the memory the system counts, and:
//! - over the warning, writes it down once, in the log and the crash journal, and lets go of what Skia keeps to draw faster;
//! - over the restart line, starts the app again if nobody has used it for ten minutes and nothing runs that a restart would
//!   cut short ([`blockers`]), else says so with a button, at most hourly;
//! - past the ceiling (or over the restart line with the computer nearly out of what it can give), starts it again even in
//!   use, after a copy of a deck with unsaved changes;
//! - and once a run writes "rising" when the memory has grown steadily for ten minutes.
//!
//! At most two of its restarts in six hours; past that it only says so. Nothing here asks for a frame. On Android there is
//! none: the system ends an app for memory itself.
//!
//! Where it is not Kotlin's: a deck Auto save could not write keeps the app from starting again as one with Auto save off does,
//! and minutes that waited together end it once; there is no collector's heap to tell apart from the rest, so all of the process counts as what
//! may rise; and Material's ground is still here, so there is no motion of its to hold.

use neue_core::crash::CrashEntry;
use neue_core::crash::crash_entry::{self, crash_fingerprint};
use neue_core::deck::untitled::in_a_file;
use neue_core::duel::matches::series::night_rest;
use neue_core::kotlin;
use neue_core::perf::memory_guard::{self, Act, MemoryRise, Scene};
use neue_core::ydk::file_names;
use neue_pages::ai::AiState;
use neue_pages::ai::apart;
use neue_pages::ai::course::Studies;
use neue_pages::ai::crews;
use neue_pages::ai::exams::Exams;
use neue_pages::ai::hearing;
use neue_pages::ai::ladder::Ladders;
use neue_pages::ai::nights;
use neue_pages::ai::playbook_series::PlaybookSeries;
use neue_pages::ai::seminar;
use neue_pages::effects::goldfish::GoldfishRuns;
use neue_pages::lab::Labs;
use neue_pages::library::{civil, fixed};
use neue_pages::lounge::center;
use neue_pages::mapper::Mappers;
use neue_pages::mapper::series::Series;
use neue_pages::mapper::training::Training;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::shell::{App, Note};
use neue_pages::shootout::Shootouts;
use neue_pages::study;
use neue_pages::world::Worlds;
use neue_pages::{backups, deck_files, imports, library, present, site, start, sync, updates};
use neue_profile::DataRoot;
use std::cell::Cell;
use std::rc::Rc;

use crate::crash;
use crate::crash_copy::{Standing, Whole};
use crate::health::Memory;
use crate::log::{self, Log};
use crate::unkept::Way;
use crate::{Host, Leaves, lost, owes_deck, spare, unkept};

/// What it says to the run after one it ended (`MARKER`).
const MARKER: &str = "operator/guard-restart.txt";
/// Where a deck with unsaved changes is copied.
const RECOVERED: &str = "recovered";
/// The deck has changes that are kept nowhere.
pub(crate) const UNSAVED: &str = "unsaved changes to the deck";
const RESTARTED: &str = "memory-guard: restarted";
/// The most of its words in the journal, in UTF-16 units.
const HEADLINE: usize = 500;

/// What it keeps from one minute to the next.
pub struct Guard {
    log: Log,
    version: String,
    system: String,
    memory: memory_guard::Memory,
    rise: MemoryRise,
    /// Whether it said that the memory rises.
    rose: bool,
    /// Whether it said that the app is to end: the minutes still on their way to it say nothing more.
    ended: bool,
}

impl Guard {
    /// Begun for a run whose log is `log`, knowing the restarts it made in the last hours, which its count survives.
    pub fn new(log: Log, version: &str, system: &str) -> Self {
        let id = crash_fingerprint::of(RESTARTED).id;
        let since = log::now() - memory_guard::LOOP_WINDOW_MS;
        let mine = |e: &CrashEntry| e.kind == crash_entry::GUARD && e.id == id && e.at >= since;
        let mut restarts: Vec<i64> = crash::entries(&log.root()).iter().filter(|e| mine(e)).map(|e| e.at).collect();
        restarts.sort_unstable();
        let memory = memory_guard::Memory { restarts, ..memory_guard::Memory::default() };
        Self {
            log,
            version: version.into(),
            system: system.into(),
            memory,
            rise: MemoryRise::default(),
            rose: false,
            ended: false,
        }
    }

    /// Its words in the log and in the crash journal, where they are no crash.
    fn journal(&self, key: &str, words: &str, page: &str, running: Vec<String>) {
        self.log.event(words);
        let print = crash_fingerprint::of(key);
        let headline: Vec<u16> = words.encode_utf16().take(HEADLINE).collect();
        crash::write(
            &self.log.root(),
            &CrashEntry {
                kind: crash_entry::GUARD.to_string(),
                at: log::now(),
                version: self.version.clone(),
                system: self.system.clone(),
                session: self.log.session.clone(),
                headline: String::from_utf16_lossy(&headline),
                fingerprint: print.key,
                id: print.id,
                page: page.to_string(),
                running,
                log: self.log.last_lines(),
                ..CrashEntry::default()
            },
            self.log.zone(),
        );
    }
}

/// One thing a restart would cut short, in words, and whether it goes on.
type Work = (&'static str, fn(&App) -> bool);

/// How the two that say which and how many begin.
const SWARM: &str = "swarm ";
const UNITS: &str = "Heavy Swarm: ";
/// What goes on again by itself.
pub(crate) const SYNC: &str = "a sync";

/// Kotlin's list (`restartBlockers`), in its order and its words: `tests/waits.rs` holds it to that list. Something new that a
/// restart would cut short is a line in both.
const WORK: [Work; 33] = [
    ("Ai is answering in the panel", |app| app.held::<AiState>().is_some_and(AiState::running) || apart::answers(app)),
    (SWARM, |app| !crews::at_work(app).is_empty()),
    (UNITS, |app| crews::units_at_work(app).is_some()),
    ("a course study", |app| {
        app.held::<Studies>().is_some_and(|s| s.running) || studies(app).is_some_and(study::Studies::runs)
    }),
    ("a course's exam", |app| {
        app.held::<Studies>().is_some_and(|s| s.exam.running) || studies(app).is_some_and(study::Studies::sits)
    }),
    ("the microphone is open", hearing::microphone),
    ("talk mode", hearing::talking),
    ("Ai is speaking aloud", hearing::aloud),
    ("the speech model is downloading", hearing::fetching),
    ("Ai's test scores", |app| app.held::<Exams>().is_some_and(Exams::running)),
    ("a trial of the lab", |app| app.held::<Labs>().is_some_and(Labs::runs)),
    ("a Gameplay Mapper run", |app| app.held::<Mappers>().is_some_and(Mappers::busy)),
    ("the Mapper's training", |app| app.held::<Training>().is_some_and(Training::running)),
    ("a goldfish run", |app| app.held::<GoldfishRuns>().is_some_and(|g| g.running().is_some())),
    ("a Shootout fit", |app| app.held::<Shootouts>().is_some_and(|s| s.thinking || s.versus.thinking)),
    ("Ai's exam on Shootout's hands", |app| app.held::<Shootouts>().is_some_and(|s| s.teach.exam_running())),
    ("Ai judging Shootout's hands again", |app| app.held::<Shootouts>().is_some_and(|s| s.compared().is_some())),
    ("a script of Ai World", |app| app.held::<Worlds>().is_some_and(|w| w.running().is_some())),
    ("a duel over the network", |app| app.held::<Duels>().is_some_and(|d| d.networked() && d.can_leave())),
    ("an Ai vs Ai match", |app| app.held::<Duels>().is_some_and(|d| d.matches.running())),
    ("a review of a duel", |app| app.held::<Duels>().is_some_and(Duels::reviewing)),
    ("simulated matches", |app| app.held::<Series>().is_some_and(|s| s.playing().is_some())),
    ("the playbook's series", |app| app.held::<PlaybookSeries>().is_some_and(PlaybookSeries::running)),
    ("a series with the brain and without", |app| app.held::<Duels>().is_some_and(|d| d.pairs.running())),
    ("the ladder", |app| app.held::<Ladders>().is_some_and(Ladders::running)),
    ("the Lounge is open", center::is_open),
    ("a seminar recording", seminar::bar::recording),
    ("a take recording or rendering", |app| present::takes::recording(app) || present::takes::renders(app)),
    ("a backup", |app| backups::working(app).is_some()),
    (SYNC, sync::running),
    ("your site being updated", site::busy),
    ("an update downloading", |app| updates::coming(app).is_some()),
    (UNSAVED, |app| owes_deck(app) && !app.builder.prefs.auto_save),
];

/// The studies themselves: the panel's own say what these said on the last tick.
fn studies(app: &App) -> Option<&study::Studies> {
    app.held::<study::Studies>()
}

/// What of it a night's games are played beside ([`neue_pages::ai::nights`]): none of it needs the processor for long, and none
/// changes what Ai knows of a deck. A Lounge left open would keep them from ever being played.
const BESIDE: [&str; 7] = [
    "the Lounge is open",
    "a duel over the network",
    "a backup",
    "a sync",
    "your site being updated",
    "an update downloading",
    UNSAVED,
];

/// The names of all it can wait for, in order.
pub fn waits_for() -> impl Iterator<Item = &'static str> {
    WORK.iter().map(|(name, _)| *name)
}

/// What the app is doing that starting it again would cut short, in words (`restartBlockers`).
pub fn blockers(app: &App) -> Vec<String> {
    let said = |name: &'static str| match name {
        SWARM => crews::at_work(app),
        UNITS => crews::units_at_work(app).into_iter().collect(),
        name => vec![name.to_string()],
    };
    WORK.iter().filter(|(_, goes_on)| goes_on(app)).flat_map(|(name, _)| said(name)).collect()
}

fn mb(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// `yyyyMMdd-HHmmss` and `HH:mm` of `ms` where the clock is `ahead` of UTC.
pub(crate) fn stamps(ms: i64, ahead: i64) -> (String, String) {
    let here = ms.saturating_add(ahead);
    let (year, month, day) = civil(here.div_euclid(86_400_000));
    let s = here.rem_euclid(86_400_000) / 1_000;
    let (hour, minute) = (s / 3_600, s % 3_600 / 60);
    (format!("{year:04}{month:02}{day:02}-{hour:02}{minute:02}{:02}", s % 60), format!("{hour:02}:{minute:02}"))
}

impl Host {
    /// A minute gone by, for what is done while nobody is there: the nights of the person's decks.
    pub fn quiet(&mut self) {
        let now = self.now();
        let idle = !self.dialog && self.app.ambient.since(now) >= night_rest::IDLE_MS;
        let busy = blockers(&self.app).iter().any(|name| !BESIDE.contains(&name.as_str()));
        nights::minute(&mut self.app, idle, busy, now);
    }

    /// A minute gone by with `read` the memory now: what the guard makes of it. Whether the app is to end and start again
    /// now; everything it would have kept is kept already.
    pub fn guard(&mut self, guard: &mut Guard, read: &Memory) -> bool {
        if guard.ended {
            return true;
        }
        let (Some(process), Some(physical)) = (read.process().map(mb), read.total.map(mb)) else { return false };
        let commit = read.commit;
        let limits = memory_guard::limits(physical, commit.map(|(limit, _)| mb(limit)));
        let left = commit.and_then(|(_, left)| left).map(mb);
        let page = self.shell.page().title();
        // Whoever is choosing a file is there, though the window hears nothing of it.
        let idle = !self.dialog && self.app.ambient.since(self.now()) >= memory_guard::IDLE_MS;
        if idle && process >= limits.restart_mb && self.app.builder.prefs.auto_save {
            // Kotlin takes a deck for saved where Auto save is on. One still owed after so long is one its write failed for:
            // it is tried again, and where it fails again the deck is as unsaved as it is with Auto save off.
            self.save();
        }
        let mut running = blockers(&self.app);
        if idle && owes_deck(&self.app) && self.app.builder.prefs.auto_save {
            running.push(UNSAVED.to_string());
        }
        if guard.rise.add(process, 0) && !std::mem::replace(&mut guard.rose, true) {
            let words = format!(
                "The app's memory rose {} MB a minute for {} minutes: now {process} MB",
                guard.rise.per_minute(),
                MemoryRise::MINUTES
            );
            guard.journal("memory-guard: rising", &words, page, running.clone());
        }
        let now = log::now();
        let scene = Scene { idle, busy: !running.is_empty() };
        let act = memory_guard::decide(process, limits, scene, &guard.memory, now, left);
        guard.memory = memory_guard::after(&guard.memory, act, now);
        let said = format!("{} GB", fixed(process as f64 / 1_024.0, 1));
        if act != Act::None {
            // What Skia keeps so that the next frame is quicker: it is made again as it is drawn.
            skia_safe::graphics::purge_all_caches();
        }
        match act {
            Act::None => false,
            Act::Warn => {
                let (warn, restart) = (limits.warn_mb, limits.restart_mb);
                let words = format!("The app's memory is {said} (warning at {warn} MB, restart at {restart} MB)");
                guard.journal("memory-guard: high", &words, page, running);
                false
            }
            Act::Note => {
                let why = if running.is_empty() { "in use".to_string() } else { running.join(", ") };
                guard.log.event(&format!("memory-guard: {said}, over {} MB; not restarted: {why}", limits.restart_mb));
                let words = format!(
                    "Neue's memory has grown to {said}. Restart it when convenient: it opens again on the deck you saved last, \
                     in the same place on the screen. The page you are on is not kept."
                );
                self.app.notes.say(Note::new(words).with("Restart", |app| app.start_again = true).lasting(60_000));
                self.invalidate();
                false
            }
            // Not with a deck that is nowhere else: nobody is there to be asked.
            Act::Restart => self.before_starting_again(guard, &said, false),
        }
    }

    /// The person chose the note's Restart: as the guard's own, with a copy of a deck that has unsaved changes. The memory is
    /// read only then: this is asked at every turn of the window's loop, a pointer's every move among them (B541).
    pub fn start_again(&mut self, guard: &mut Guard, read: impl FnOnce() -> Memory) -> bool {
        if !std::mem::take(&mut self.app.start_again) {
            return false;
        }
        let said = format!("{} GB", fixed(read().process().map_or(0, mb) as f64 / 1_024.0, 1));
        let anyway = self.lets_go();
        let goes = self.before_starting_again(guard, &said, anyway);
        if !goes {
            self.asks_first(Way::Again);
        }
        goes
    }

    /// Everything kept, a copy of a deck with unsaved changes with it, and what happened written down for the next run and the
    /// journal. Whether it may: nothing is done where no copy of the deck could be written, unless it goes `anyway`.
    fn before_starting_again(&mut self, guard: &mut Guard, grown: &str, anyway: bool) -> bool {
        let root = guard.log.root();
        let now = log::now();
        let (stamp, minute) = stamps(now, (self.app.zone)(now));
        let copy = owes_deck(&self.app).then(|| self.recovered(&root, &stamp)).flatten().map(|(name, _)| name);
        if copy.is_none() && !anyway && owes_deck(&self.app) && !library::is_kept(&self.app) {
            return false;
        }
        self.keep_settings();
        let kept = |name: &String| format!(" {}", kept_as(name));
        let words = format!(
            "Neue restarted itself at {minute} because its memory had grown to {grown}, and opened again on the deck you saved \
             last. It is written in the crash journal.{}",
            copy.as_ref().map(kept).unwrap_or_default()
        );
        leave_word(&root, &words);
        // The log and the journal are sent, and hold none of the person's words: where the copy is, never what it is called.
        let kept = if copy.is_some() { ", unsaved deck kept in the recovered folder" } else { "" };
        let running = blockers(&self.app);
        guard.journal(RESTARTED, &format!("Restarted at {grown}{kept}"), self.shell.page().title(), running);
        guard.ended = true;
        true
    }

    /// How the app is to close by itself now, where it was told to ([`Host::leaves`]): a copy of a deck with unsaved changes is
    /// kept first, and the next start says where.
    pub fn leaving(&mut self) -> Option<Leaves> {
        let leaves = self.leaves.take()?;
        if !self.app.builder.prefs.auto_save {
            self.copy_unsaved();
        }
        Some(leaves)
    }

    /// A copy of a deck with changes nobody saved, as the app goes, and a word of it for the next start (B996). None of a deck
    /// that is in the library as it stands, changed and changed back or not: the library is given a moment to say so, and one
    /// that does not answer is no reason to lose a change. The same deck is copied once, however often the app is told to go.
    /// Whether the deck is somewhere now.
    pub(crate) fn copy_unsaved(&mut self) -> bool {
        let owed = self.app.folder.clone().filter(|_| owes_deck(&self.app));
        let Some(root) = owed.filter(|_| !library::is_kept(&self.app)) else {
            self.uncopy();
            return true;
        };
        let now = log::now();
        let (stamp, _) = stamps(now, (self.app.zone)(now));
        let copied = self.recovered(&root, &stamp);
        if let Some((name, true)) = &copied {
            leave_word(&root, &kept_as(name));
        }
        copied.is_some()
    }

    /// The deck copied while the library is still waited for, so that nothing it waits for can lose it. Where the library takes it after
    /// all the copy goes again ([`Host::copy_unsaved`]).
    /// Whether it lies there now, and the next start will say so.
    pub(crate) fn copy_early(&mut self) -> bool {
        let Some(root) = self.app.folder.clone().filter(|_| owes_deck(&self.app)) else { return true };
        let now = log::now();
        let (stamp, _) = stamps(now, (self.app.zone)(now));
        let mut made = self.recovered(&root, &stamp);
        // One of this deck as it was before has the room that this one needs.
        if made.is_none()
            && let Some(Early { name, .. }) = &self.early
            && let Some(was) = copy_of(&root, name)
        {
            let at = format!("{RECOVERED}/{name}");
            let _ = root.remove_file(&at);
            made = self.recovered(&root, &stamp);
            if made.is_none() {
                let _ = root.write(&at, was.as_bytes());
            }
        }
        match made {
            Some((name, true)) => {
                let before = match self.early.take() {
                    Some(Early { name: was, before }) => {
                        // One made within the same second is in its place already.
                        if was != name {
                            let _ = root.remove_file(&format!("{RECOVERED}/{was}"));
                        }
                        before
                    }
                    None => root.read(MARKER).ok(),
                };
                let said = leave_word(&root, &kept_as(&name));
                self.early = Some(Early { name, before });
                self.last.copied(true);
                // One nobody is told of is one nobody finds.
                if !said {
                    self.uncopy();
                }
                said
            }
            Some(_) => true,
            None => false,
        }
    }

    /// The same as a phone's app goes out of sight, where Android may end it with no word more (B1815): one copy, of the deck as it stands now,
    /// which goes at the next such moment that finds the deck in the library.
    pub(crate) fn copy_out_of_sight(&mut self) {
        if !owes_deck(&self.app) || library::is_kept(&self.app) {
            return self.uncopy();
        }
        let was = self.early.take();
        self.copy_early();
        match (was, &mut self.early) {
            // Nothing new was written: the one that lies there is of this very deck, or the disk took no other.
            (was, None) => self.early = was,
            (Some(was), Some(early)) => {
                early.before = was.before;
                // Two of one second have one name, and are one file.
                if let Some(root) = self.app.folder.as_ref().filter(|_| was.name != early.name) {
                    let _ = root.remove_file(&format!("{RECOVERED}/{}", was.name));
                }
            }
            (None, Some(_)) => {}
        }
    }

    /// The copy made early is of a deck that is in the library now: it goes, and what waited to be said before it waits again.
    pub(crate) fn uncopy(&mut self) {
        let (Some(Early { name, before }), Some(root)) = (self.early.take(), &self.app.folder) else { return };
        let _ = root.remove_file(&format!("{RECOVERED}/{name}"));
        if root.read(MARKER).is_ok_and(|said| said == kept_as(&name).as_bytes()) {
            let _ = match before {
                Some(words) => root.write(MARKER, &words),
                None => root.remove_file(MARKER),
            };
        }
        self.copied = None;
        self.last.copied(false);
    }

    /// The builder's deck as a `.ydkx` in the recovered folder (`recoveryCopy`): its name, and whether it was written now. One
    /// whose name the folder will not take is called "deck".
    fn recovered(&mut self, root: &DataRoot, stamp: &str) -> Option<(String, bool)> {
        let (text, called) = (deck_files::whole(&self.app)?, self.app.builder.name.clone());
        if let Some(last) = self.copied.as_ref().filter(|last| last.text == text && last.called == called) {
            return Some((last.file.clone(), false));
        }
        let file = write_copy(root, &called, &text, stamp)?;
        self.copied = Some(Copied { text, called, file: file.clone() });
        Some((file, true))
    }

    /// Where the deck nobody saved is left for a crash's hook to copy.
    pub fn standing(&self) -> Standing {
        self.standing.clone()
    }

    /// The deck left there as it stands now, where it was changed since: between two inputs, so it is whole.
    pub(crate) fn leave_standing(&mut self) {
        let owed = owes_deck(&self.app);
        let stamp = owed.then(|| {
            let (id, edits, name) = self.app.builder.stamp();
            (id.map(str::to_string), edits, name.to_string())
        });
        if stamp == self.stood {
            return;
        }
        let whole = self.app.folder.clone().filter(|_| owed).and_then(|root| {
            let (text, called) = (deck_files::whole(&self.app)?, self.app.builder.name.clone());
            Some(Whole { root, called, text, ahead: (self.app.zone)(log::now()) })
        });
        self.standing.is(whole);
        self.stood = stamp;
    }

    /// The last run ended in the crash of `trace`: said, and in one with the deck it kept, once that is known ([`Host::restarted`]).
    pub fn crashed(&mut self, trace: &str) {
        self.app.notes.beside(crash::note(trace));
        self.crashed = Some(trace.to_string());
    }

    /// What the last run left for this one (`sayWhatWasLeft`), with the deck it kept a copy of offered beside it.
    pub fn restarted(&mut self, root: &DataRoot) {
        let lost = lost::heard(root);
        let lost = (!lost.is_empty()).then(|| unkept::lost_words(&lost));
        // On the library's own thread, after all else a start asks of it.
        if let Some(library) = &mut self.app.library {
            let root = root.clone();
            library.ask_last(move |_| spare::is_kept(&root));
        }
        let Ok(bytes) = root.read(MARKER) else {
            if let Some(words) = lost {
                self.app.notes.beside(Note::new(words).lasting(20_000).staying());
            }
            return;
        };
        let words = String::from_utf8_lossy(&bytes).into_owned();
        let copy = copy_named(&words).map(str::to_string);
        let again = self.app.android && copy.is_some();
        let text = copy.as_deref().filter(|_| again).and_then(|file| copy_of(root, file));
        if copy.as_ref().zip(text).is_some_and(|(file, text)| library::holds_copy(&self.app, called_in(file), &text)) {
            let _ = root.remove_file(MARKER);
            return;
        }
        // After a crash the deck comes first, and one note says both (B1851): a person looks for their deck, and another stands there.
        let crash = self.crashed.take_if(|_| copy.is_some() && !again);
        let says = match (&crash, &copy) {
            (Some(_), Some(file)) => {
                self.app.notes.over(crash::SAID);
                let deck = match called_in(file) {
                    "" | "deck" | "unknown" => "Your deck".to_string(),
                    name => format!("Your deck \u{201c}{name}\u{201d}"),
                };
                // The copy is of the moment it broke, unless there was no room for another than an earlier one.
                let broke = crash::entries(root).iter().map(|entry| entry.at).max();
                let was = broke.and_then(|at| earlier(file, at.saturating_add((self.app.zone)(at))));
                let was = was.map_or_else(|| "as you left it".to_string(), |when| format!("as it was at {when}"));
                format!("{} {deck} is {was}.", crash::SAID)
            }
            _ => words.clone(),
        };
        let says = lost.map_or_else(|| says.clone(), |lost| format!("{says} {lost}"));
        self.left =
            Some(Left { words, says, crash, root: root.clone(), again, stands: false, answered: Rc::default() });
        self.say_what_was_left();
    }

    /// It is said until it was answered or has run out, and only then let go of: there is one place for a note, and another's (a
    /// crash's, say) takes it. Then it waits for that one to go and is said again; an app closed meanwhile says it at the next start.
    ///
    /// On Android the recovered folder is the app's own, where nobody can look, so an offer that ran out is made again at every start
    /// until it is answered or put away (B1287). It is left out once the library holds what the copy holds, and it stands aside for
    /// the setup and the update, whose buttons are where it stands.
    pub(crate) fn say_what_was_left(&mut self) {
        let Some(left) = &mut self.left else { return };
        // Answered, whatever its action has to say in its place.
        if left.again && !left.answered.get() && (start::open(&self.app) || updates::asking(&self.app)) {
            if std::mem::take(&mut left.stands) {
                self.app.notes.over(&left.says);
                self.invalidate();
            }
            return;
        }
        let said = self.app.notes.said().filter(|_| !left.answered.get());
        match said {
            // What passes stands beside it, in one note with it.
            Some(note) => left.stands = note.words().starts_with(&left.says),
            None if left.stands || left.answered.get() => {
                // Unless this run has left a word of its own since.
                if (left.answered.get() || !left.again)
                    && left.root.read(MARKER).is_ok_and(|now| now == left.words.as_bytes())
                {
                    let _ = left.root.remove_file(MARKER);
                }
                self.left = None;
            }
            None => {
                let note = Note::new(left.says.clone());
                let note = match copy_named(&left.words).map(str::to_string) {
                    Some(file) => {
                        let answered = Rc::clone(&left.answered);
                        let opens = move |app: &mut App| {
                            answered.set(true);
                            open_copy(app, &file);
                        };
                        let note = note.with("Open", opens).lasting(60_000);
                        let away = Rc::clone(&left.answered);
                        match &left.crash {
                            _ if left.again => note.dismissed(move |_| away.set(true)),
                            Some(trace) => note.staying().also(crash::REPORT, crash::copies(trace)),
                            None => note,
                        }
                    }
                    None => note.lasting(20_000),
                };
                left.stands = true;
                self.app.notes.say(note);
                self.invalidate();
            }
        }
    }
}

/// What the last run left to be said, where it lies, and whether it stands in the window now.
pub(crate) struct Left {
    /// As the last run wrote them.
    words: String,
    /// As they are said.
    says: String,
    /// The trace of the crash that run ended in, whose report is offered beside the deck.
    crash: Option<String>,
    root: DataRoot,
    /// It is said at every start until it is answered.
    again: bool,
    stands: bool,
    /// Its action was pressed, or it was put away.
    answered: Rc<Cell<bool>>,
}

/// The deck copied last: what it held, what it was called, and its file.
pub(crate) struct Copied {
    text: String,
    called: String,
    file: String,
}

/// The file of a copy made before the library had its say, and the words that waited for the next start until then.
pub(crate) struct Early {
    name: String,
    before: Option<Vec<u8>>,
}

/// What stands round the copy's name in the words a run leaves for the next, which are read again there to offer it. The Kotlin
/// app's are the same.
const KEPT_AS: (&str, &str) = ("Your unsaved deck was kept as ", " in the recovered folder.");

/// `text`, the deck called `called`, written in the recovered folder: its file's name. One whose name the folder will not take is
/// called "deck".
pub(crate) fn write_copy(root: &DataRoot, called: &str, text: &str, stamp: &str) -> Option<String> {
    // Its own name, in whatever letters: the deck is called by it again.
    let own = file_names::safe(&format!("{}.ydkx", in_a_file(called)));
    spare::in_need(root, || {
        root.create_dir(RECOVERED).ok()?;
        [own.strip_suffix(".ydkx").unwrap_or("deck"), "deck"]
            .into_iter()
            .map(|name| format!("{name} {stamp}.ydkx"))
            .find(|name| root.write(&format!("{RECOVERED}/{name}"), text.as_bytes()).is_ok())
    })
}

/// Whether nothing waits to be said at the next start.
pub(crate) fn says_nothing(root: &DataRoot) -> bool {
    root.is_none(MARKER)
}

/// `words` left for the next start. Whether they lie there.
pub(crate) fn leave_word(root: &DataRoot, words: &str) -> bool {
    let write = || root.create_dir("operator").and_then(|()| root.write(MARKER, words.as_bytes())).ok();
    spare::in_need(root, write).is_some()
}

/// Whether what waits for the next start is `words`.
pub(crate) fn is_left(root: &DataRoot, words: Option<&str>) -> bool {
    words.is_some_and(|words| root.read(MARKER).is_ok_and(|left| left == words.as_bytes()))
}

/// Nothing waits for it any more.
pub(crate) fn lets_go(root: &DataRoot) {
    let _ = root.remove_file(MARKER);
}

pub(crate) fn kept_as(file: &str) -> String {
    format!("{}{file}{}", KEPT_AS.0, KEPT_AS.1)
}

/// The copy `words` name: a file of the recovered folder's own, and nothing elsewhere.
fn copy_named(words: &str) -> Option<&str> {
    let (_, after) = words.split_once(KEPT_AS.0)?;
    let (file, _) = after.split_once(KEPT_AS.1)?;
    (file.strip_suffix(".ydkx").is_some() && !file.contains(['/', '\\'])).then_some(file)
}

/// The copy put on the builder as a deck of its own, under the name it had, with the one there kept first as for any import.
fn open_copy(app: &mut App, file: &str) {
    let Some(text) = app.folder.as_ref().and_then(|root| copy_of(root, file)) else {
        app.failed(format!("{file} could not be read in the recovered folder."));
        return;
    };
    let _ = imports::recovered(app, called_in(file), &text);
}

/// What `file` of the recovered folder holds, where it reads.
fn copy_of(root: &DataRoot, file: &str) -> Option<String> {
    String::from_utf8(root.read(&format!("{RECOVERED}/{file}")).ok()?).ok()
}

/// When the copy `file` was made, by the clock on the wall, where that is more than a minute before `broke`, which is by it too.
fn earlier(file: &str, broke: i64) -> Option<String> {
    let made = file.strip_suffix(".ydkx")?.rsplit_once(' ')?.1;
    let (limit, _) = stamps(broke.saturating_sub(60_000), 0);
    if made.len() != limit.len() || made >= limit.as_str() {
        return None;
    }
    let time = format!("{}:{}", made.get(9..11)?, made.get(11..13)?);
    if made.get(..8) == limit.get(..8) {
        return Some(time);
    }
    let (month, day): (i64, i64) = (made.get(4..6)?.parse().ok()?, made.get(6..8)?.parse().ok()?);
    Some(format!("{time} on {day} {}", library::short_month(month)))
}

/// What the deck in `file` of the recovered folder is called: the file's name without its moment.
fn called_in(file: &str) -> &str {
    let stem = file.strip_suffix(".ydkx").unwrap_or(file);
    kotlin::trim(stem.rsplit_once(' ').map_or(stem, |(name, _)| name))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use neue_core::model::card::CardId;
    use neue_kit::fonts::Fonts;

    use super::*;
    use crate::{builder, seed};

    /// The made-up scene with a card more in its deck, which nobody saved.
    fn unsaved() -> (tempfile::TempDir, Arc<DataRoot>, Host) {
        let dir = tempfile::tempdir().expect("a folder");
        let root = Arc::new(DataRoot::open_at(&dir.path().join("data")).expect("a data folder"));
        let scene = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
        seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
        let fonts = Fonts::new().expect("the fonts");
        let mut host = Host::new(fonts, builder::own(Ok(&root)), None, Box::new(|_| {}));
        host.app.builder.prefs.auto_save = false;
        host.app.builder.deck.main.push(CardId(900_000_001));
        host.app.builder.dirty = true;
        (dir, root, host)
    }

    fn copies(root: &DataRoot) -> Vec<String> {
        let mut all = root.files(RECOVERED).expect("listed");
        all.sort();
        all
    }

    /// The copy the next start will offer: what it holds.
    fn offered(root: &DataRoot) -> Option<String> {
        let words = String::from_utf8(root.read(MARKER).ok()?).expect("words");
        copy_of(root, copy_named(&words).expect("a copy is named"))
    }

    /// Told to go twice, with a change between or none: the last word is always of the deck as it stands.
    #[test]
    fn the_next_start_is_offered_the_deck_as_it_was_last() {
        let (_dir, root, mut host) = unsaved();
        host.leaves = Some(Leaves::Again);
        assert_eq!(host.leaving(), Some(Leaves::Again));
        assert_eq!(offered(&root), deck_files::whole(&host.app), "as it went");
        let first = copies(&root);
        assert!(host.copy_unsaved());
        assert_eq!((copies(&root), first.len()), (first, 1), "once");
        host.app.builder.deck.main.push(CardId(900_000_001));
        assert!(host.copy_unsaved());
        assert_eq!(offered(&root), deck_files::whole(&host.app), "another card since");
        host.app.builder.name = "Lamps".to_string();
        assert!(host.copy_unsaved());
        assert_eq!(offered(&root), deck_files::whole(&host.app), "another name since");
        assert!(copies(&root).iter().any(|name| name.starts_with("recovered/Lamps 20")), "{:?}", copies(&root));
        // One nobody named is called as such files always were.
        host.app.builder.name = neue_pages::library::UNTITLED.to_string();
        assert!(host.copy_unsaved());
        let named = |name: &String| name.starts_with("recovered/Untitled Deck 20");
        assert!(copies(&root).iter().any(named), "{:?}", copies(&root));
    }

    /// The deck was copied as the app was told to go, and then its memory's guard starts it again: its words name that copy.
    #[test]
    fn a_restart_names_the_copy_that_is_there_already() {
        let (_dir, root, mut host) = unsaved();
        assert!(host.copy_unsaved());
        let mut guard =
            Guard::new(Log::started(Arc::clone(&root), "Neue (Rust preview) 1.2.3", |_| 0), "1.2.3", "here");
        host.app.start_again = true;
        let none = || Memory { own: None, resident: None, free: None, total: None, commit: None };
        assert!(host.start_again(&mut guard, none));
        assert_eq!(copies(&root).len(), 1);
        assert_eq!(offered(&root), deck_files::whole(&host.app));
        let all = crash::entries(&root);
        let [entry] = all.as_slice() else { panic!("one entry: {all:?}") };
        assert_eq!((entry.system.as_str(), entry.running.as_slice()), ("here", [UNSAVED.to_string()].as_slice()));
        assert_eq!(entry.fingerprint, crash_fingerprint::of(RESTARTED).key);
    }

    /// The copy made while the library was waited for goes once the deck is in the library, and is made again for a later change; a
    /// word left meanwhile by another is not touched.
    #[test]
    fn a_copy_taken_back_is_made_again_when_it_is_needed() {
        let (_dir, root, mut host) = unsaved();
        for step in ["the turn before the close", "the close"] {
            host.last.at(step);
        }
        host.last.owes(crate::last::COPY);
        let (changed, mut kept) = (host.app.builder.deck.clone(), host.app.builder.deck.clone());
        kept.main.pop();
        for other in [false, true, false] {
            host.app.builder.deck = changed.clone();
            host.copy_early();
            assert_eq!((copies(&root).len(), offered(&root)), (1, deck_files::whole(&host.app)));
            assert!(!host.last.owes_a_deck(), "it lies beside the library");
            if other {
                leave_word(&root, "Somebody else's word.");
            }
            host.app.builder.deck = kept.clone();
            assert!(host.copy_unsaved(), "in the library as it stands");
            assert!(copies(&root).is_empty() && host.last.owes_a_deck());
            assert_eq!(root.read(MARKER).ok(), other.then(|| b"Somebody else's word.".to_vec()));
            let _ = root.remove_file(MARKER);
        }
        host.app.builder.dirty = false;
        host.copy_early();
        assert!(copies(&root).is_empty(), "nothing is unsaved");
    }

    /// What is offered is read by the name the last run left, so only a name of the folder's own is one.
    #[test]
    fn only_a_file_of_the_recovered_folder_is_offered() {
        assert_eq!(copy_named(&kept_as("Lamps 20261225-101010.ydkx")), Some("Lamps 20261225-101010.ydkx"));
        for file in ["../secrets/a.ydkx", "..\\a.ydkx", "/a.ydkx", "a.txt", "a.ydkx.txt", ""] {
            assert_eq!(copy_named(&kept_as(file)), None, "{file}");
        }
        assert_eq!(copy_named("Neue restarted itself."), None);
    }

    /// A moment as the person's clock has it, behind UTC or ahead of it and over midnight either way.
    /// "As you left it" is said of what was copied as it broke alone.
    #[test]
    fn a_copy_from_before_the_crash_says_when_it_was_made() {
        // 25 December 2026, 21:16:00 by the clock on the wall.
        let broke = 1_798_233_360_000;
        assert_eq!(stamps(broke, 0).0, "20261225-211600");
        let was = |file: &str| earlier(file, broke);
        assert_eq!(was("Lantern Parade 20261225-211558.ydkx"), None);
        assert_eq!(was("Lantern Parade 20261225-211410.ydkx").as_deref(), Some("21:14"));
        assert_eq!(was("Lantern Parade 20261224-211410.ydkx").as_deref(), Some("21:14 on 24 Dec"));
        assert_eq!(was("Lantern Parade.ydkx"), None);
    }

    #[test]
    fn a_moment_is_named_by_the_clock_on_the_wall() {
        const HOUR: i64 = 3_600_000;
        let at = 1_797_893_759_999;
        for (ahead, stamp, minute) in [
            (0, "20261221-225559", "22:55"),
            (2 * HOUR, "20261222-005559", "00:55"),
            (-23 * HOUR, "20261220-235559", "23:55"),
            (5 * HOUR + HOUR / 2, "20261222-042559", "04:25"),
        ] {
            assert_eq!(stamps(at, ahead), (stamp.to_string(), minute.to_string()), "{ahead}");
        }
        assert_eq!(stamps(0, 0).0, "19700101-000000");
        assert_eq!(stamps(86_399_999, 0), ("19700101-235959".to_string(), "23:59".to_string()));
        assert_eq!(stamps(20_000 * 86_400_000, 0).0, "20241004-000000");
        assert_eq!(stamps(82_800_000, 0).1, "23:00");
        assert_eq!(stamps(3_661_000, 0), ("19700101-010101".to_string(), "01:01".to_string()));
    }
}
