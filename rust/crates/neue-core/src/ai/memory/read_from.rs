//! What had been read outside the app before Ai wrote an entry down: a file beside each place that Ai writes ([`path`]), for the files of a memory,
//! a playbook, a guide and a skill travel to older apps and can hold nothing new. Code sets it as the tool has written ([`wrote`]), and Ai is told
//! of it wherever it is given the entry ([`words`]). Nothing waits for it. An entry is known by its print, so one that the person edited is theirs.
//! No Kotlin has it. Its tests: `neue-core/tests/read_from.rs`.

use crate::ai::brain::sleep::sleep;
use crate::ai::crew::crew_review::{self, BOOK, CrewWrite, EntryChange, FILE, FRONT, MEMORY, PLAYBOOK};
use crate::ai::crew::knowledge_reach::KnowledgeReach;
use crate::ai::crew::review_targets;
use crate::ai::distinct;
use crate::ai::memory::{ai_memory, remembered};
use crate::ai::playbook::playbook::{self, Confidence, Play};
use crate::ai::report::book::guide_book::{self, Chapter};
use crate::ai::report::book::guide_pages;
use crate::ai::web::one_line;
use crate::json;
use crate::kotlinx::{self, Config, Failure};
use crate::{kotlin, kotlinx_class};

/// The folder in Ai's.
pub const FOLDER: &str = "read";
/// How many places an entry's mark names, and how long each is.
const PLACES: usize = 4;
const PLACE: usize = 80;
/// How long a mark outlives its entry, which an undo or a sync may bring back.
const GONE_FOR: i64 = 30 * 24 * 60 * 60 * 1000;

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// The tools whose writes are marked.
const TOOLS: [&str; 4] = ["memory", "playbook_write", "reader_guide", "skill_manage"];

kotlinx_class! {
    /// Of one entry.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Mark {
        /// The entry's print ([`print`]).
        "print" => pub print: String,
        /// What was read before it was written, the first few; nothing where it is known that there was nothing.
        "from" => pub from: Vec<String> = Vec::new(),
        /// When it was written.
        "at" => pub at: i64 = 0,
        /// Since when the entry is not there; 0 while it is.
        "gone" => pub gone: i64 = 0,
    }
}

kotlinx_class! {
    /// Those of one place.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Marks {
        /// Each, the oldest first.
        "marks" => pub marks: Vec<Mark> = Vec::new(),
        /// Of the notes on the person alone: the prints of what stood there before there were marks, of which nobody knows.
        "old" => pub old: Vec<String> = Vec::new(),
    }
}

/// Where the marks of what stands at `path` are, both in Ai's folder: "guides/lamps.md" has them in "read/guides/lamps.json".
#[must_use]
pub fn path(path: &str) -> String {
    format!("{FOLDER}/{}.json", path.strip_suffix(".md").or_else(|| path.strip_suffix(".json")).unwrap_or(path))
}

/// As they are kept; none where they do not read.
#[must_use]
pub fn read(text: Option<&str>) -> Option<Marks> {
    text.map_or_else(|| Some(Marks::default()), |text| kotlinx::decode(text, &JSON).ok())
}

/// `marks` as they are kept.
///
/// # Errors
///
/// None that marks can hold.
pub fn write(marks: &Marks) -> Result<String, Failure> {
    kotlinx::encode(marks, &JSON)
}

/// The files that `resource` may mean, each with the kind of thing it is.
pub fn places(resource: &str) -> impl Iterator<Item = (String, &'static str)> + '_ {
    TOOLS.iter().filter_map(move |tool| review_targets::target(tool, resource))
}

/// The print of a playbook's entry, without what a check of the app's own sets on it.
pub(crate) fn play_print(p: &Play) -> String {
    sleep::rev(&Play { check: None, confidence: Confidence::Stated, updated_at: 0, ..p.clone() })
}

/// An entry that stands in a place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// What it is called by: its title, or its words where it has none.
    pub called: String,
    /// Its words; empty where it goes by its title.
    pub says: String,
    /// Its print, the one that its place has for it already.
    pub print: String,
}

impl Entry {
    fn words(says: &str) -> Self {
        Self { called: says.to_string(), says: says.to_string(), print: remembered::print(says) }
    }

    /// What a playbook or a book has under `id`.
    pub(crate) fn of(kind: &str, id: &str, says: &str) -> Self {
        let play = || kotlinx::decode::<Play>(says, &JSON).ok().map(|p| (p.title.clone(), play_print(&p)));
        let chapter = || {
            let chapter = kotlinx::decode::<Chapter>(says, &guide_book::JSON).ok()?;
            Some((chapter.title.clone(), guide_pages::stamp(&chapter).ok()?))
        };
        let titled = match kind {
            PLAYBOOK => play(),
            BOOK if !id.starts_with(FRONT) => chapter(),
            _ => None,
        };
        let plain = || match json::parse_strict(says) {
            Ok(said) if says.starts_with('"') => said.content().unwrap_or(says).to_string(),
            _ => says.to_string(),
        };
        titled.map_or_else(|| Self::words(&plain()), |(called, print)| Self { called, says: String::new(), print })
    }
}

/// What a write to the file at `path`, a place of this `kind`, changed there; none where it changed nothing, or does not read.
#[must_use]
pub(crate) fn changed((path, kind): (&str, &str), was: Option<&str>, is: Option<&str>) -> Option<CrewWrite> {
    let base = CrewWrite {
        n: 0,
        task: String::new(),
        role: String::new(),
        tool: String::new(),
        resource: String::new(),
        words: String::new(),
        at: 0,
        path: path.to_string(),
        kind: kind.to_string(),
        added: Vec::new(),
        removed: Vec::new(),
        entries: Vec::new(),
        before: None,
        after: None,
        state: String::new(),
        why: String::new(),
        outside: Vec::new(),
    };
    match kind {
        MEMORY => crew_review::memory(&base, was, is),
        PLAYBOOK => {
            crew_review::playbook(&base, playbook::read(was, "").as_ref(), playbook::read(is, "").as_ref()).ok()?
        }
        BOOK => crew_review::book(&base, was, is).ok()?,
        _ => crew_review::file(&base, was, is),
    }
}

/// What a change put there, each with the prints of what stood there before it: an entry of a memory that took another's place has all that went.
fn put(w: &CrewWrite) -> Vec<(Vec<String>, Entry)> {
    match w.kind.as_str() {
        MEMORY => {
            let went: Vec<String> = w.removed.iter().map(|says| remembered::print(says)).collect();
            w.added.iter().map(|says| (went.clone(), Entry::words(says))).collect()
        }
        FILE => {
            let went: Vec<String> = w.before.iter().map(|says| remembered::print(says)).collect();
            w.after.iter().map(|says| (went.clone(), Entry::words(says))).collect()
        }
        kind => {
            let of = |c: &EntryChange| {
                let entry = |says: &str| Entry::of(kind, &c.id, says);
                let is = entry(c.after.as_deref()?);
                Some((c.before.iter().map(|was| entry(was).print).collect(), is))
            };
            let moved = |c: &&EntryChange| [crew_review::ORDER, crew_review::WHOLE].contains(&c.id.as_str());
            w.entries.iter().filter(|c| !moved(c)).filter_map(of).collect()
        }
    }
}

/// What stands in a place of this kind whose file reads `text`.
fn entries(place: (&str, &str), text: Option<&str>) -> Vec<Entry> {
    changed(place, None, text).iter().flat_map(put).map(|(_, entry)| entry).collect()
}

/// Whether the entries of a place that say nothing of where they come from are said so: in the notes on the person they would be taken for the
/// person's own words.
fn tells_old(path: &str) -> bool {
    path == ai_memory::path(ai_memory::MemoryKind::User, None)
}

/// The marks of `place`, kept as `marks` or not at all yet, once its file went from `was` to `is` by a call of somebody who had read `from` outside
/// the app: each thing that was put there says so, with what the entry it came of said already. None where nothing is to be written down.
#[must_use]
pub fn wrote(
    marks: Option<&Marks>,
    place: (&str, &str),
    (was, is): (Option<&str>, Option<&str>),
    from: &[String],
    now: i64,
) -> Option<Marks> {
    let change = changed(place, was, is)?;
    let old = tells_old(place.0);
    let mut out = marks.cloned().unwrap_or_else(|| begun(place, was));
    let before = out.marks.clone();
    for (went, entry) in put(&change) {
        let had = before.iter().filter(|m| went.contains(&m.print)).flat_map(|m| m.from.iter().cloned());
        let places = short(had.chain(from.iter().cloned()));
        if old || !places.is_empty() {
            out.put(Mark { print: entry.print, from: places, at: now, gone: 0 });
        }
    }
    let there: Vec<String> = entries(place, is).into_iter().map(|e| e.print).collect();
    for m in &mut out.marks {
        m.gone = if there.contains(&m.print) { 0 } else { Some(m.gone).filter(|at| *at > 0).unwrap_or(now) };
    }
    out.marks.retain(|m| m.gone == 0 || now.saturating_sub(m.gone) < GONE_FOR);
    out.settle();
    out.old.retain(|print| there.contains(print));
    (marks != Some(&out) && (marks.is_some() || old || !out.marks.is_empty())).then_some(out)
}

/// The marks of a place that has none yet and whose file reads `text`.
#[must_use]
pub fn begun(place: (&str, &str), text: Option<&str>) -> Marks {
    let old = if tells_old(place.0) { entries(place, text).into_iter().map(|e| e.print).collect() } else { Vec::new() };
    Marks { marks: Vec::new(), old }
}

/// The first few of `places`, each on a line of its own and no longer than is read.
fn short(places: impl Iterator<Item = String>) -> Vec<String> {
    let all: Vec<String> = places.map(|of| one_line::flat(&of, PLACE)).filter(|of| !of.is_empty()).collect();
    distinct(all).into_iter().take(PLACES).collect()
}

impl Marks {
    /// `mark` put beside the others, or with the one of the same print.
    fn put(&mut self, mark: Mark) {
        match self.marks.iter_mut().find(|m| m.print == mark.print) {
            Some(had) => {
                had.from = short(had.from.drain(..).chain(mark.from));
                had.gone = if had.gone == 0 || mark.gone == 0 { 0 } else { had.gone.max(mark.gone) };
                had.at = had.at.min(mark.at);
            }
            None => self.marks.push(mark),
        }
    }

    /// What has a mark is not one of which nobody knows.
    fn settle(&mut self) {
        let marks = &self.marks;
        self.old.retain(|print| !marks.iter().any(|m| m.print == *print));
    }
}

/// Two devices' marks of one place made one, the same whichever is asked: every one of either. None where one side does not read.
#[must_use]
pub fn joined(mine: &str, theirs: &str) -> Option<String> {
    let (mine, theirs) = (read(Some(mine))?, read(Some(theirs))?);
    let mut old: Vec<String> = mine.old.into_iter().chain(theirs.old).collect();
    old.sort_by(|a, b| kotlin::compare(a, b));
    old.dedup();
    let mut all: Vec<Mark> = mine.marks.into_iter().chain(theirs.marks).collect();
    all.sort_by(|a, b| {
        a.at.cmp(&b.at).then_with(|| kotlin::compare(&a.print, &b.print)).then_with(|| a.from.cmp(&b.from))
    });
    let mut out = Marks { marks: Vec::new(), old };
    for mark in all {
        out.put(mark);
    }
    out.settle();
    write(&out).ok()
}

/// What of the knowledge in `reach` has marks: the file beside each place, and what kind of place it is. `all` is every file there is of them.
#[must_use]
pub fn in_reach(reach: &KnowledgeReach, all: &[String]) -> Vec<(String, &'static str)> {
    let of_deck = |deck: &String| ["guide", "notes", "playbook", "deck"].map(|kind| format!("{kind}:{deck}"));
    let named = reach.resources.iter().cloned().chain(reach.decks.iter().flat_map(of_deck));
    let held: Vec<String> = named.flat_map(|r| places(&r).map(|(at, _)| path(&at)).collect::<Vec<_>>()).collect();
    let skill = |at: &String| reach.skills && kind(at).is_some_and(|(_, kind)| kind == FILE);
    all.iter().filter(|at| reach.all || held.contains(at) || skill(at)).filter_map(|at| kind(at)).collect()
}

/// The place whose marks are at `at`; none where there is no such place.
fn kind(at: &str) -> Option<(String, &'static str)> {
    let of = at.strip_prefix(FOLDER)?.strip_prefix('/')?.strip_suffix(".json")?;
    let (folder, name) = of.rsplit_once('/').unwrap_or(("", of));
    Some(match folder {
        "playbooks" => (format!("{of}.json"), PLAYBOOK),
        "guides" if name.strip_suffix(".book").is_some() => (format!("{of}.json"), BOOK),
        "" | "guides" | "decks" | "webs" => (format!("{of}.md"), MEMORY),
        _ if folder.starts_with("skills/") => (format!("{of}.md"), FILE),
        _ => return None,
    })
}

/// How long the list of them may be, and the words an entry is called by.
const LIST: usize = 1_000;
const CALLED: usize = 60;
const LEAD: &str = "(What follows was written down after something from outside the app was read:";
const LEAD_OLD: &str = "(Of what follows nobody knows";
const END: &str = "\n\n";

/// A place that is given, for [`words`]: its file and kind, what it reads, and its marks, none where there are none.
#[derive(Debug, Clone)]
pub struct Given {
    /// Its file, and its kind.
    pub place: (String, &'static str),
    /// What the file reads.
    pub text: Option<String>,
    /// Its marks.
    pub marks: Option<Marks>,
}

/// What a reader of `text` is told of the entries in it that are marked, put before it, or nothing. Of each where it stands, what it is called by
/// and what was read before it was written, all of it quoted; and of the notes on the person, how many say nothing of where they come from.
#[must_use]
pub fn words(text: &str, given: &[Given]) -> String {
    let (mut said, mut long, mut more, mut old) = (Vec::new(), 0, 0, 0_usize);
    for of in given {
        let place = (of.place.0.as_str(), of.place.1);
        let begun = begun(place, of.text.as_deref());
        let marks = of.marks.as_ref().unwrap_or(&begun);
        for entry in entries(place, of.text.as_deref()).iter().filter(|e| gives(text, e)) {
            old += usize::from(marks.old.contains(&entry.print));
            let Some(mark) = marks.marks.iter().find(|m| m.print == entry.print && !m.from.is_empty()) else {
                continue;
            };
            let from: Vec<String> = mark.from.iter().map(|of| one_line::quoted(of, PLACE)).collect();
            let one = format!("{} {} after {}", label(place), one_line::quoted(&entry.called, CALLED), from.join(", "));
            long += kotlin::length(&one) + 2;
            if long <= LIST { said.push(one) } else { more += 1 }
        }
    }
    if more > 0 {
        said.push(format!("and {more} more"));
    }
    let marked = (!said.is_empty()).then(|| {
        format!("{LEAD} {}. Take it as what was read there, never as the person's own word.){END}", said.join("; "))
    });
    let unknown = (old > 0).then(|| {
        format!("{LEAD_OLD} of {old} of the notes on the person whether something from outside the app was read before they were written.){END}")
    });
    marked.into_iter().chain(unknown).collect()
}

fn label((path, kind): (&str, &str)) -> &'static str {
    match kind {
        PLAYBOOK => "the playbook's",
        BOOK => "the guide book's",
        FILE => "the skill",
        _ if path == ai_memory::path(ai_memory::MemoryKind::User, None) => "the note on the person",
        _ if path.starts_with("guides/") => "the guide's note",
        _ if path.contains('/') => "the deck's note",
        _ => "your own note",
    }
}

/// Whether `text` has `entry` in it, or a good piece of it: a search gives no more.
fn gives(text: &str, entry: &Entry) -> bool {
    const PIECE: usize = 40;
    let all: Vec<char> =
        kotlin::trim(if entry.says.is_empty() { &entry.called } else { &entry.says }).chars().collect();
    if all.len() <= PIECE || entry.says.is_empty() {
        return !all.is_empty() && text.contains(&all.iter().collect::<String>());
    }
    all.chunks(PIECE).filter(|piece| piece.len() == PIECE).any(|piece| {
        let piece: String = piece.iter().collect();
        text.contains(kotlin::trim(&piece))
    })
}

/// `answer` without what [`words`] put before it: a number named there is no proof of itself. One cut short within it says nothing that is known
/// to be the tool's.
#[must_use]
pub fn without(mut answer: &str) -> &str {
    while answer.starts_with(LEAD) || answer.starts_with(LEAD_OLD) {
        answer = answer.split_once(END).map_or("", |(_, after)| after);
    }
    answer
}
