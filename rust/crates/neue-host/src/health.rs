//! What the app knows of its own health (`docs/PERFORMANCE.md` §1; `:neue`'s `platform/DiagnosticLog.kt`,
//! `platform/WindowFrames.kt` and `platform/ProcessMemory.kt`): a line a minute in the log, saying the memory the system
//! counts against the process, the frames drawn and by what, and the page in view, so a leak or a window that draws at rest
//! shows in the log of the night it happened.
//!
//! With it go the hours each version runs here (`RunHoursKeeper.kt`), which a release's crashes and spend are read against.
//!
//! What Kotlin's line says and this one does not: the heap in use and committed, what is not heap, direct buffers and the
//! JVM's threads. There is no collector here and nothing of its to say: what the process holds is what it asked for.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::kotlin;
use neue_core::operator::operator_log;
use neue_core::operator::run_hours::{self, RunHours};
use neue_profile::DataRoot;

use crate::log::{self, Log};

/// How often the memory and what is going on are written down (`EVERY_MS`).
pub const EVERY: Duration = Duration::from_mins(1);
/// The seconds the frames are counted over (`SLOTS`).
const SLOTS: u64 = 60;
/// The most of one note, in UTF-16 units (`note`).
const NOTE: usize = 200;
const KB: u64 = 1024;
const MB: u64 = 1024 * 1024;

fn held<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The memory of the process and of the computer as the system counts them, in MB; what it would not say is none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Memory {
    /// What is the process's alone: Windows' private bytes (the commit charge), Linux' resident memory backed by no file.
    pub own: Option<u64>,
    /// What of the process is in memory now.
    pub resident: Option<u64>,
    /// The computer's memory not in use.
    pub free: Option<u64>,
    /// The computer's memory.
    pub total: Option<u64>,
    /// What Windows lets every program ask for together, memory and pagefile, and what is left of it.
    pub commit: Option<(u64, Option<u64>)>,
}

impl Memory {
    /// Linux' and Android's, from the words of `/proc/self/status` and `/proc/meminfo`.
    pub fn of_proc(status: &str, meminfo: &str) -> Self {
        let kb = |text: &str, key: &str| {
            let value = text.lines().find_map(|line| line.strip_prefix(key)?.strip_prefix(':'))?;
            let value = kotlin::trim_end(kotlin::trim(value).strip_suffix("kB")?);
            value.parse::<u64>().ok().map(|kb| kb / KB)
        };
        Self {
            own: kb(status, "RssAnon"),
            resident: kb(status, "VmRSS"),
            free: kb(meminfo, "MemAvailable"),
            total: kb(meminfo, "MemTotal"),
            commit: None,
        }
    }

    /// The same, read now; nothing where there is no such file.
    pub fn read_proc() -> Self {
        let read = |path: &str| std::fs::read_to_string(path).unwrap_or_default();
        Self::of_proc(&read("/proc/self/status"), &read("/proc/meminfo"))
    }

    /// What Windows says, in bytes: the process's private bytes and working set, the computer's memory available and whole,
    /// the pagefile's size, and how much more than the whole memory every program has asked for together. While that is
    /// nothing, what is left to ask for is not known, only that it is at least the pagefile's size.
    pub fn of_windows(own: u64, working: u64, (free, total): (u64, u64), (pagefile, over): (u64, u64)) -> Self {
        let left = (over > 0).then(|| pagefile.saturating_sub(over) / MB);
        Self {
            own: some(own),
            resident: some(working),
            free: some(free),
            total: some(total),
            commit: some(total).map(|_| ((total + pagefile) / MB, left)),
        }
    }

    /// The process's own memory, for the guard: what is its alone, else what of it is in memory.
    pub fn process(&self) -> Option<u64> {
        self.own.or(self.resident)
    }

    /// In the minute line's words: the computer's, then the process's, as the system names them.
    pub fn words(&self, system: System) -> String {
        let mut parts = Vec::new();
        if let Some((free, total)) = self.free.zip(self.total) {
            parts.push(format!("the computer {free} MB free of {total}"));
        }
        let (own, resident) = match system {
            System::Windows => (self.own.map(|n| format!("private {n} MB")), "working set"),
            System::Other => (self.own.map(|n| format!("anonymous {n} MB")), "resident"),
        };
        let resident = self.resident.map(|n| format!("{resident} {n} MB"));
        let said = match system {
            System::Windows => [own, resident],
            System::Other => [resident, own],
        };
        let said: Vec<String> = said.into_iter().flatten().collect();
        if !said.is_empty() {
            parts.push(format!("process {}", said.join(", ")));
        }
        if parts.is_empty() { "not known".to_string() } else { parts.join(" \u{b7} ") }
    }
}

/// A count of bytes in MB; none for a system that said nothing.
fn some(bytes: u64) -> Option<u64> {
    (bytes > 0).then_some(bytes / MB)
}

/// Whose words the memory is said in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    /// Private bytes and the working set.
    Windows,
    /// Resident memory, and what of it no file backs.
    Other,
}

/// The system this was built for.
pub const HERE: System = if cfg!(target_os = "windows") { System::Windows } else { System::Other };

/// The frames drawn in the last sixty seconds, a slot a second (`WindowFrames`). Counting asks for none.
#[derive(Debug, Default)]
pub struct Frames {
    /// The second each slot was last counted in, from one, and its frames.
    slots: Vec<(u64, u32)>,
}

impl Frames {
    /// A frame was drawn in `second`.
    pub fn drew(&mut self, second: u64) {
        self.slots.resize(SLOTS as usize, (0, 0));
        let slot = &mut self.slots[(second % SLOTS) as usize];
        if slot.0 != second + 1 {
            *slot = (second + 1, 0);
        }
        slot.1 = slot.1.saturating_add(1);
    }

    /// How many in the sixty seconds that end with `second`.
    pub fn last_minute(&self, second: u64) -> u32 {
        let within = |at: u64| at > 0 && at <= second + 1 && second + 1 - at < SLOTS;
        self.slots.iter().filter(|(at, _)| within(*at)).fold(0, |n, (_, frames)| n.saturating_add(*frames))
    }
}

/// The hours each version runs here (`RunHoursKeeper`): a launch, then its minutes, kept every [`HoursKeeper::EVERY`] of them
/// and as the app closes. Only this writes them. A write that fails is tried again with the next.
struct HoursKeeper {
    root: Arc<DataRoot>,
    version: String,
    /// What the file held as the app was launched, with the launch and the minutes since; those alone while it cannot be read.
    hours: RunHours,
    unsaved: u32,
    /// When the app was launched and how many minutes ago, while the file has not been read: it is not written over (B1423).
    unread: Option<(i64, i64)>,
}

impl HoursKeeper {
    /// Minutes between two writes (`SAVE_EVERY`).
    const EVERY: u32 = 10;
    /// `OperatorLog.FOLDER`.
    const FOLDER: &str = operator_log::FOLDER;

    fn launched(root: Arc<DataRoot>, version: &str, now: i64) -> Self {
        let kept = Self::kept(&root);
        let unread = kept.is_none().then_some((now, 0));
        let hours = kept.unwrap_or_default().launched(version, now);
        let mut keeper = Self { root, version: version.to_string(), hours, unsaved: 0, unread };
        keeper.save();
        keeper
    }

    /// The hours the file holds; none while it is there and cannot be read.
    fn kept(root: &DataRoot) -> Option<RunHours> {
        match root.read(&Self::file()) {
            Ok(bytes) => Some(RunHours::read(Some(&String::from_utf8_lossy(&bytes)))),
            Err(_) => root.is_none(&Self::file()).then(RunHours::default),
        }
    }

    fn file() -> String {
        format!("{}/{}", Self::FOLDER, run_hours::FILE)
    }

    fn minute(&mut self, now: i64) {
        self.hours = self.hours.ticked(&self.version, now, 1);
        self.unsaved += 1;
        if let Some((_, minutes)) = &mut self.unread {
            *minutes += 1;
        }
        if self.unsaved >= Self::EVERY {
            self.save();
        }
    }

    fn closing(&mut self) {
        if self.unsaved > 0 {
            self.save();
        }
    }

    fn save(&mut self) {
        if let Some((launched, minutes)) = self.unread {
            let Some(kept) = Self::kept(&self.root) else { return };
            // The minutes after the launch, as they were counted.
            let last = self.hours.versions.iter().map(|span| span.last).max().unwrap_or(launched);
            self.hours = kept.launched(&self.version, launched);
            if minutes > 0 {
                self.hours = self.hours.ticked(&self.version, last, minutes);
            }
            self.unread = None;
        }
        let written = self
            .root
            .create_dir(Self::FOLDER)
            .and_then(|()| self.root.write(&Self::file(), self.hours.write().as_bytes()));
        if written.is_ok() {
            self.unsaved = 0;
        }
    }
}

/// The app's health, watched for as long as it runs.
pub struct Health {
    log: Log,
    /// How the system's memory is read here.
    memory: fn() -> Memory,
    began: Instant,
    frames: Mutex<Frames>,
    /// What draws the window, once it has drawn (`WindowFrames.api`).
    draws: Mutex<Option<&'static str>>,
    /// What is going on, by what is doing it (`doing`).
    doing: Mutex<BTreeMap<String, String>>,
    hours: Mutex<HoursKeeper>,
}

impl Health {
    /// Watched from now on, its lines written in `log`; `version` was launched.
    pub fn new(log: Log, version: &str, memory: fn() -> Memory) -> Arc<Self> {
        let root = log.root();
        Self::with_its_hours(log, root, version, memory)
    }

    /// The same, its hours kept in `root`, which are written whole: on a share the log goes on after another computer was there, and they do not
    /// go over that one's.
    pub fn with_its_hours(log: Log, root: Arc<DataRoot>, version: &str, memory: fn() -> Memory) -> Arc<Self> {
        let hours = Mutex::new(HoursKeeper::launched(root, version, log::now()));
        Arc::new(Self {
            hours,
            log,
            memory,
            began: Instant::now(),
            frames: Mutex::default(),
            draws: Mutex::default(),
            doing: Mutex::default(),
        })
    }

    /// A line a minute from now on, on a thread of its own that ends with the process; `told` is handed the memory read for it.
    pub fn watch(self: &Arc<Self>, told: impl Fn(Memory) + Send + 'static) {
        let health = Arc::clone(self);
        // Where it cannot be started there are no minutes in the log; everything else goes on.
        let _ = thread::Builder::new().name("the diagnostic log".into()).spawn(move || {
            loop {
                thread::sleep(EVERY);
                told(health.minute());
            }
        });
    }

    /// A frame was drawn by `by`. The first is said in the log, with how long the app took to it.
    pub fn drew(&self, by: &'static str) {
        let since = self.began.elapsed();
        held(&self.frames).drew(since.as_secs());
        if held(&self.draws).replace(by).is_none() {
            self.log.event(&format!("first frame drawn, {} ms after its log", since.as_millis()));
        }
    }

    /// What `what` is doing now, in the minute's line; none when it is done.
    pub fn note(&self, what: &str, line: Option<&str>) {
        let mut doing = held(&self.doing);
        match line.filter(|line| !kotlin::is_blank(line)) {
            Some(line) => {
                let line: Vec<u16> = line.replace('\n', " ").encode_utf16().take(NOTE).collect();
                doing.insert(what.to_string(), String::from_utf16_lossy(&line));
            }
            None => _ = doing.remove(what),
        }
    }

    /// The memory now, and the frames of the last minute once one was drawn (`DiagnosticSystem.memory`).
    pub fn now(&self) -> String {
        self.said((self.memory)())
    }

    fn said(&self, memory: Memory) -> String {
        let mut said = memory.words(HERE);
        if let Some(by) = *held(&self.draws) {
            let frames = held(&self.frames).last_minute(self.began.elapsed().as_secs());
            said.push_str(&format!(" \u{b7} {frames} frames in the last minute, {by}"));
        }
        said
    }

    /// The minute's line, and the memory read for it.
    pub fn minute(&self) -> Memory {
        let memory = (self.memory)();
        let mut line = format!("memory {}", self.said(memory));
        for (what, doing) in &*held(&self.doing) {
            line.push_str(&format!(" \u{b7} {what}: {doing}"));
        }
        self.log.event(&line);
        held(&self.hours).minute(log::now());
        memory
    }

    /// One thing that happened, in the log.
    pub fn event(&self, words: &str) {
        self.log.event(words);
    }

    /// The app closed as a program should, but for what `left` says ([`crate::last::Last::words`]).
    pub fn closed(&self, left: &str) {
        self.log.event(&format!("closed{left} \u{b7} memory {}", self.now()));
        held(&self.hours).closing();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATUS: &str = "Name:\tneue\nVmPeak:\t  900000 kB\nVmRSS:\t  205824 kB\nRssAnon:\t  102400 kB\nThreads:\t9\n";
    const MEMINFO: &str = "MemTotal:       16384000 kB\nMemFree:          100 kB\nMemAvailable:    8192000 kB\n";

    #[test]
    fn linux_says_what_is_in_memory_and_what_of_it_no_file_backs() {
        let memory = Memory::of_proc(STATUS, MEMINFO);
        assert_eq!(
            (memory.own, memory.resident, memory.free, memory.total),
            (Some(100), Some(201), Some(8_000), Some(16_000))
        );
        let said = "the computer 8000 MB free of 16000 \u{b7} process resident 201 MB, anonymous 100 MB";
        assert_eq!(memory.words(System::Other), said);
        assert_eq!(memory.process(), Some(100), "what is its alone is what grows");
        // Each reading may fail, and is left out.
        assert_eq!(Memory::of_proc("VmRSS:\t2048 kB", "").words(System::Other), "process resident 2 MB");
        assert_eq!(
            Memory::of_proc("VmRSS:\tmany kB\nRssAnon: 5", MEMINFO).words(System::Other),
            "the computer 8000 MB free of 16000"
        );
        assert_eq!(Memory::default().words(System::Other), "not known");
        assert_eq!(Memory { resident: Some(7), ..Memory::default() }.process(), Some(7));
    }

    #[test]
    fn windows_says_the_private_bytes_first_and_what_is_left_to_ask_for_once_it_is_known() {
        let gb = 1024 * MB;
        let memory = Memory::of_windows(812 * MB, 640 * MB, (4 * gb, 16 * gb), (48 * gb, 10 * gb));
        let said = "the computer 4096 MB free of 16384 \u{b7} process private 812 MB, working set 640 MB";
        assert_eq!(memory.words(System::Windows), said);
        assert_eq!(memory.commit, Some((65_536, Some(38_912))));
        assert_eq!(memory.process(), Some(812));
        let small = Memory::of_windows(MB, MB, (gb, 16 * gb), (gb, 0));
        assert_eq!(
            Memory::of_windows(1_048_575, 1_048_576, (0, 0), (0, 0)).words(System::Windows),
            "process private 0 MB, working set 1 MB"
        );
        assert_eq!(Memory::of_windows(0, 17_179_869_184, (0, 0), (0, 0)).resident, Some(16_384));
        assert_eq!(small.commit, Some((17_408, None)), "a small pagefile is not one that is nearly used up");
        assert_eq!(Memory::of_windows(0, 0, (0, 0), (0, 0)), Memory::default(), "a system that said nothing");
    }

    /// Read from the system for as long as this is a Linux: a hundred megabytes asked for and written to are seen.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_process_is_seen_to_grow() {
        // The other tests' threads are this process too, and may let go of some of theirs between the two readings: then it is
        // read again.
        let mut seen = Vec::new();
        let after = loop {
            let before = Memory::read_proc();
            let held = std::hint::black_box(vec![1_u8; 100 * MB as usize]);
            let after = Memory::read_proc();
            seen.push(after.own.expect("read") - before.own.expect("read"));
            if seen.last().is_some_and(|grew| (90..200).contains(grew)) {
                break after;
            }
            assert!(seen.len() < 20, "{seen:?} MB for {}", held.len());
        };
        assert!(after.total >= after.free);
    }

    #[test]
    fn the_frames_of_the_last_sixty_seconds_are_counted_and_no_older_ones() {
        let mut frames = Frames::default();
        assert_eq!(frames.last_minute(0), 0, "none drawn");
        for second in [0, 0, 1, 59] {
            frames.drew(second);
        }
        assert_eq!(frames.last_minute(59), 4);
        assert_eq!(frames.last_minute(60), 2, "the first second is a minute ago");
        assert_eq!(frames.last_minute(61), 1);
        frames.drew(60);
        assert_eq!(frames.last_minute(60), 3, "a slot used again begins again");
        assert_eq!(frames.last_minute(118), 2);
        assert_eq!(frames.last_minute(119), 1);
        assert_eq!(frames.last_minute(10_000), 0, "a night at rest");
        assert_eq!(frames.last_minute(58), 1, "a frame of a later second is not of this minute");
    }

    fn health() -> (tempfile::TempDir, Arc<DataRoot>, Arc<Health>) {
        let dir = tempfile::tempdir().expect("a folder");
        let root = Arc::new(DataRoot::open_at(&dir.path().join("data")).expect("the preview's folder"));
        let log = Log::started(Arc::clone(&root), "one", |_| 0);
        let memory = || Memory { resident: Some(201), own: Some(100), ..Memory::default() };
        (dir, root, Health::new(log, "1.2.3", memory))
    }

    /// The log's lines without their stamps.
    fn lines(root: &DataRoot) -> Vec<String> {
        let text = String::from_utf8(root.read("logs/neue.log").expect("a log")).expect("words");
        text.lines().map(|line| line[21..].to_string()).collect()
    }

    #[test]
    fn a_minute_says_the_memory_the_frames_what_draws_them_and_what_is_going_on() {
        let (_dir, root, health) = health();
        let memory = format!("memory {}", health.now());
        assert!(
            memory.starts_with("memory process ") && memory.contains("201 MB") && memory.contains("100 MB"),
            "{memory}"
        );
        health.minute();
        for _ in 0..3 {
            health.drew("software");
        }
        health.note("study", Some("chapter 3\nof 9"));
        health.note("page", Some("Builder"));
        health.note("a", Some(" "));
        health.minute();
        health.note("study", None);
        health.note("page", Some(&"\u{e9}".repeat(300)));
        health.minute();
        health.closed("");
        let said = lines(&root);
        assert_eq!(said[1], memory, "no frame yet: nothing is said of them");
        assert!(said[2].starts_with("first frame drawn, ") && said[2].ends_with(" ms after its log"), "{}", said[2]);
        let frames = "3 frames in the last minute, software";
        assert_eq!(said[3], format!("{memory} \u{b7} {frames} \u{b7} page: Builder \u{b7} study: chapter 3 of 9"));
        assert_eq!(said[4], format!("{memory} \u{b7} {frames} \u{b7} page: {}", "\u{e9}".repeat(200)));
        assert_eq!(said[5], format!("closed \u{b7} {memory} \u{b7} {frames}"));
        assert_eq!(said.len(), 6);
        assert!(Log::started(root, "two", |_| 0).previous.expect("a run").closed);
    }

    /// The hours held for a while as the app opens are not begun again over: what was counted meanwhile is added once they read (B1423).
    #[test]
    fn hours_that_cannot_be_read_now_are_added_to_and_not_begun_again() {
        const NOON: i64 = 1_797_811_200_000;
        const MINUTE: i64 = 60_000;
        let (_dir, root, _) = health();
        let at = HoursKeeper::file();
        root.write(&at, RunHours::default().launched("1.2.2", 5).ticked("1.2.2", 9, 600).write().as_bytes())
            .expect("kept");
        let was = root.read(&at).expect("kept");
        let whole = RunHours::read(std::str::from_utf8(&was).ok());
        root.refuse(&at, u32::MAX);
        let mut keeper = HoursKeeper::launched(Arc::clone(&root), "1.2.3", NOON);
        for n in 1..=i64::from(HoursKeeper::EVERY) {
            keeper.minute(NOON + n * MINUTE);
        }
        root.refuse(&at, 0);
        assert!(root.read(&at).expect("kept") == was, "written over");
        keeper.minute(NOON + 11 * MINUTE);
        keeper.closing();
        let said = String::from_utf8(root.read(&at).expect("kept")).expect("words");
        let counted = whole.launched("1.2.3", NOON).ticked("1.2.3", NOON + 11 * MINUTE, 11);
        assert_eq!(said, counted.write());
        // They were added once.
        keeper.minute(NOON + 12 * MINUTE);
        keeper.closing();
        let said = String::from_utf8(root.read(&at).expect("kept")).expect("words");
        assert_eq!(said, counted.ticked("1.2.3", NOON + 12 * MINUTE, 1).write());
    }

    #[test]
    fn hours_the_disk_refused_are_written_at_the_next_minute() {
        const NOON: i64 = 1_797_811_200_000;
        let dir = tempfile::tempdir().expect("a folder");
        let root = Arc::new(DataRoot::open_at(&dir.path().join("data")).expect("a data folder"));
        root.write(HoursKeeper::FOLDER, b"in the way").expect("written");
        let mut keeper = HoursKeeper::launched(Arc::clone(&root), "1.2.3", NOON);
        for n in 1..=i64::from(HoursKeeper::EVERY) {
            keeper.minute(NOON + n);
        }
        root.remove_file(HoursKeeper::FOLDER).expect("out of the way");
        keeper.minute(NOON + 11);
        let said = String::from_utf8(root.read(&HoursKeeper::file()).expect("kept")).expect("words");
        assert_eq!(said, RunHours::default().launched("1.2.3", NOON).ticked("1.2.3", NOON + 11, 11).write());
    }

    /// A clock set back, or a laptop closed for a night, changes neither what was counted nor what comes first.
    #[test]
    fn hours_are_the_minutes_the_app_was_up_whatever_the_clock_says() {
        const NOON: i64 = 1_797_811_200_000;
        const NIGHT: i64 = 9 * 3_600_000;
        let (_dir, root, _) = health();
        root.remove_file("operator/hours.json").expect("begun afresh");
        let mut keeper = HoursKeeper::launched(Arc::clone(&root), "1.2.3", NOON);
        keeper.minute(NOON + 60_000);
        keeper.minute(NOON + NIGHT);
        keeper.minute(NOON - NIGHT);
        keeper.closing();
        let mut later = HoursKeeper::launched(Arc::clone(&root), "1.2.4", NOON - NIGHT);
        later.minute(NOON - NIGHT + 60_000);
        later.closing();
        let kept =
            RunHours::read(Some(&String::from_utf8(root.read("operator/hours.json").expect("kept")).expect("words")));
        let old = kept.versions.iter().find(|span| span.version == "1.2.3").expect("the older");
        assert_eq!((old.launches, old.minutes, old.first, old.last), (1, 3, NOON, NOON + NIGHT));
        let new = kept.versions.iter().find(|span| span.version == "1.2.4").expect("the newer");
        assert_eq!((new.launches, new.minutes, new.last), (1, 1, NOON - NIGHT + 60_000));
    }

    #[test]
    fn a_launch_and_its_minutes_are_kept_every_ten_and_as_the_app_closes() {
        let (_dir, root, health) = health();
        let kept = || {
            RunHours::read(Some(&String::from_utf8(root.read("operator/hours.json").expect("kept")).expect("words")))
        };
        let span = |hours: &RunHours, at: usize| {
            (hours.versions[at].version.clone(), hours.versions[at].launches, hours.versions[at].minutes)
        };
        assert_eq!(span(&kept(), 0), ("1.2.3".to_string(), 1, 0), "a launch is kept at once");
        for _ in 0..9 {
            health.minute();
        }
        assert_eq!(span(&kept(), 0).2, 0, "not a write a minute");
        health.minute();
        assert_eq!(span(&kept(), 0).2, 10);
        health.minute();
        assert_eq!(span(&kept(), 0).2, 10, "and ten more until the next");
        health.closed("");
        assert_eq!(span(&kept(), 0), ("1.2.3".to_string(), 1, 11));
        assert!(kept().versions[0].first > 0 && kept().versions[0].last >= kept().versions[0].first);
        // The next version counts beside it; a file that does not read is begun again, as Kotlin begins it.
        let log = Log::started(Arc::clone(&root), "two", |_| 0);
        Health::new(log.clone(), "1.2.4", Memory::default);
        assert_eq!((span(&kept(), 0).2, span(&kept(), 1)), (11, ("1.2.4".to_string(), 1, 0)));
        root.write("operator/hours.json", b"{torn").expect("written");
        Health::new(log, "1.2.4", Memory::default);
        assert_eq!((kept().versions.len(), span(&kept(), 0)), (1, ("1.2.4".to_string(), 1, 0)));
    }
}
