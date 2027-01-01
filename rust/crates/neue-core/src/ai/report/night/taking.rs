//! A report made out of the app's own records: the crews' logs and what their agents wrote, Heavy Swarm's logs and journals, the question tray
//! and the traces of Ai's runs. Nothing here is asked of a model, and of what a model wrote only the names of things are taken.

use std::collections::HashSet;

use super::own::{Mark, Own, Reach, Seen};
use super::report::{
    self, AI, ANSWERED, APP, Aim, BUDGET, CHANGED, CHECKED, CREW, CUT_OFF, Cost, DROPPED, FAILED, GOAL, GOALS, GONE,
    Hand, Item, LEFT, Line, NEW, OTHER, OVER, PAUSED, PERSON, PROPOSALS, Place, RUN, Report, Run, SPENT, STOPPED,
    SWARM, TRACES, TRAY, UNDONE, UNSEEN, Unread, WAITS, WORKING,
};
use super::telling::{Asked, Now};
use crate::ai::crew::claim_scope;
use crate::ai::crew::crew_carry_on as carry_on;
use crate::ai::crew::crew_fold::{self, CrewSnapshot, TaskState};
use crate::ai::crew::crew_log::{self, CrewEntry};
use crate::ai::crew::crew_review::{self, CrewWrite, EntryChange};
use crate::ai::crew::proven_alone;
use crate::ai::crew::review_targets::{NONE_YET, UNREVIEWED};
use crate::ai::crew::run_profile::RunProfile;
use crate::ai::distinct;
use crate::ai::goal::judge;
use crate::ai::goal::record::{self as goal, Goal, GoalBook};
use crate::ai::playbook::playbook::{Play, Playbook};
use crate::ai::proposals::proposals::{OPEN, ProposalBook};
use crate::ai::questions::tray::{self, Question, State, Tray};
use crate::ai::swarm::campaign;
use crate::ai::swarm::campaign_log::{self, CampaignEntry, kinds};
use crate::ai::swarm::keep::draft;
use crate::ai::swarm::keep::keep_apply;
use crate::ai::swarm::keep::keep_journal::{self, JournalEntry, JournalOutcome};
use crate::ai::swarm::rests;
use crate::ai::trace::run_trace::RunTrace;
use crate::ai::web::one_line;
use crate::kotlinx::{self, Config, Map};
use crate::kotlinx_class;
use crate::sync::sha256;

/// The longest name of a thing, in characters.
pub const NAME: usize = 100;
/// The longest reason of Claude's that is told, in characters: as long as one is kept with a crew's write.
const WHY: usize = 300;
/// What the conversations of a campaign's units begin with: their work is told by the campaign's own records, and not twice.
const UNITS: &str = "swarm-";

/// A crew's records. What is none was there and did not read.
#[derive(Debug, Clone, Default)]
pub struct Crew {
    /// Its conversation.
    pub conversation: String,
    /// Each file of its log by its name, the oldest first.
    pub logs: Vec<(String, Option<Vec<CrewEntry>>)>,
    /// It works in this app now.
    pub live: bool,
    /// What its agents wrote.
    pub writes: Option<Vec<CrewWrite>>,
    /// The plan of the conversation that leads it, where there is one.
    pub plan: Option<Vec<String>>,
}

/// A campaign's records. What is none was there and did not read.
#[derive(Debug, Clone, Default)]
pub struct Campaign {
    /// Its id.
    pub id: String,
    /// Its deck.
    pub deck: String,
    /// Its log.
    pub log: Option<Vec<CampaignEntry>>,
    /// Its journal.
    pub journal: Option<Vec<JournalEntry>>,
}

/// Every record there is, as they stand together at one moment.
#[derive(Debug, Clone, Default)]
pub struct Records {
    /// Every crew.
    pub crews: Vec<Crew>,
    /// Every campaign.
    pub campaigns: Vec<Campaign>,
    /// Each deck's tray; one that did not read is none.
    pub trays: Vec<(String, Option<Tray>)>,
    /// What Ai proposed to change in each deck; one that did not read is none.
    pub proposals: Vec<(String, Option<ProposalBook>)>,
    /// The runs of the days since the last report; none where a day of them did not read.
    pub traces: Option<Vec<RunTrace>>,
    /// Each deck's goals (IMPROVEMENTS 127); one that did not read is none.
    pub goals: Vec<(String, Option<GoalBook>)>,
    /// Each deck's print as it is now: a run on another version of it proves nothing here. Where it is not known nothing is said to be proven.
    pub prints: Vec<(String, String)>,
    /// Each deck's playbook as it is now: a run of the orchestrator's own proves an entry and leaves no record but that. One that did not read
    /// is not here.
    pub books: Vec<(String, Playbook)>,
}

/// The reports as they stand together, and what is asked of them: read off the disk, and never on the window's thread.
#[derive(Debug, Clone, Default)]
pub struct Read {
    /// Each: its file under Ai's folder, what it holds, and what that says; the oldest first.
    pub reports: Vec<(String, String, Report)>,
    /// How many files there do not read.
    pub unread: usize,
    /// What this device remembers of its own; none where that does not read, and no report is made then.
    pub own: Option<Own>,
    /// What the person was shown here; none where that does not read.
    pub seen: Option<Seen>,
    /// What stands now.
    pub records: Records,
    /// This device's id.
    pub here: String,
}

/// Which device makes it, and when.
#[derive(Debug, Clone, Copy)]
pub struct Here<'a> {
    /// The device's id.
    pub on: &'a str,
    /// Its name.
    pub name: &'a str,
    /// Now.
    pub now: i64,
    /// When the run that ends began.
    pub begun: i64,
}

fn deck_of(resource: &str) -> String {
    claim_scope::target(resource).and_then(|t| t.strip_prefix("deck:").map(str::to_string)).unwrap_or_default()
}

/// The deck a run under `profile` may work on, where that is one.
fn held_to(profile: Option<&RunProfile>) -> Option<String> {
    profile.and_then(RunProfile::one_deck)
}

/// Whether a run under `profile` may write for `deck`: one held to decks by name for those, and any other for whichever.
fn may_write(profile: Option<&RunProfile>, deck: &str) -> bool {
    let Some(profile) = profile else { return true };
    let scope = profile.sanitised().scope;
    let named = scope.iter().any(|s| s.starts_with("deck:"));
    let any = scope.iter().any(|s| s == "*" || s.starts_with("decks:"));
    !named || any || deck.is_empty() || scope.iter().any(|s| s.strip_prefix("deck:") == Some(deck))
}

/// One run of a conversation's: each file of its log is a crew of its own, and never a part of the next.
struct Whole<'a> {
    file: &'a str,
    entries: &'a [CrewEntry],
    /// It is the latest, which alone may work, wait and have a plan.
    last: bool,
    live: bool,
    s: CrewSnapshot,
}

impl Crew {
    fn runs(&self) -> impl Iterator<Item = Whole<'_>> {
        let last = self.logs.len().saturating_sub(1);
        self.logs.iter().enumerate().filter_map(move |(at, (file, log))| {
            let live = self.live && at == last;
            let entries = log.as_deref()?;
            Some(Whole { file, entries, last: at == last, live, s: crew_fold::fold(entries, live) })
        })
    }

    /// Whether it may have written for `deck`, as far as can be known where what it wrote does not read.
    fn may_be(&self, deck: &str) -> bool {
        self.logs.iter().any(|(_, log)| log.is_none())
            || self.logs.is_empty()
            || self.runs().any(|r| may_write(r.s.profile.as_ref(), deck))
    }

    /// The deck a run's story is told under, once: the one it may work on, or the only one the conversation wrote for. None (empty) where it
    /// is several.
    fn home(&self, profile: Option<&RunProfile>) -> String {
        held_to(profile).unwrap_or_else(|| {
            let decks = distinct(self.writes.iter().flatten().map(|w| deck_of(&w.resource)));
            if let [one] = decks.as_slice() { one.clone() } else { String::new() }
        })
    }

    /// The home of its latest run, which is that of what does not read too.
    fn latest_home(&self) -> String {
        let last = self.runs().filter(|r| r.last).last();
        self.home(last.as_ref().and_then(|r| r.s.profile.as_ref()))
    }
}

impl Records {
    fn told(&self) -> impl Iterator<Item = &Crew> {
        self.crews.iter().filter(|c| !c.conversation.starts_with(UNITS))
    }

    fn stands<'a>(&'a self, deck: &str, web: &'a Web) -> Stands<'a> {
        let print = self.prints.iter().find(|(d, _)| d == deck).map_or("", |(_, print)| print);
        Stands { print, book: self.books.iter().find(|(d, _)| d == deck).map(|(_, book)| book), web }
    }

    /// The names of things that a write made after reading outside the app gave them.
    fn web(&self) -> Web {
        let mut out = Web { names: HashSet::new(), known: true };
        for crew in &self.crews {
            out.known &= crew.writes.is_some();
            crew.writes.iter().flatten().filter(|w| w.tainted()).for_each(|w| out.add(&w.entries));
        }
        for campaign in &self.campaigns {
            out.known &= campaign.journal.is_some();
            campaign.journal.iter().flatten().filter(|e| e.outside_sourced()).for_each(|e| out.add(&e.undo));
        }
        out
    }

    /// Every deck something here is about; the empty one where something is about none.
    #[must_use]
    pub fn decks(&self) -> Vec<String> {
        let wrote = |c: &Crew| c.writes.iter().flatten().map(|w| deck_of(&w.resource)).collect::<Vec<_>>();
        let homes =
            |c: &Crew| c.runs().map(|r| c.home(r.s.profile.as_ref())).chain([c.latest_home()]).collect::<Vec<_>>();
        let crews = self.told().flat_map(|c| wrote(c).into_iter().chain(homes(c)));
        let trays = self.trays.iter().map(|(deck, _)| deck.clone());
        let trays = trays.chain(self.proposals.iter().map(|(deck, _)| deck.clone()));
        let trays = trays.chain(self.goals.iter().map(|(deck, _)| deck.clone()));
        distinct(crews.chain(self.campaigns.iter().map(|c| c.deck.clone())).chain(trays))
    }
}

/// The names that came from outside the app, each by the entry that has it.
struct Web {
    names: HashSet<(String, String)>,
    /// Every record that would have one reads.
    known: bool,
}

impl Web {
    fn add(&mut self, changes: &[EntryChange]) {
        for c in changes {
            let (before, after) = (title(c.before.as_deref()), title(c.after.as_deref()));
            // One it only left as it was is not its own.
            if let Some(after) = after.filter(|after| before.as_ref() != Some(after)) {
                self.names.insert((c.id.clone(), after));
            }
        }
    }

    /// What a write made after reading outside may be told by: the name the thing had before it, where that is not of the web itself.
    fn had(&self, c: &EntryChange) -> String {
        let had =
            title(c.before.as_deref()).filter(|had| self.known && !self.names.contains(&(c.id.clone(), had.clone())));
        had.map_or_else(String::new, |had| name(&had))
    }
}

kotlinx_class! {
    /// An entry of a playbook or a chapter of a guide, for its name alone.
    struct Titled {
        "title" => title: String,
    }
}

/// What it is called.
fn title(text: Option<&str>) -> Option<String> {
    kotlinx::decode::<Titled>(text?, &JSON).ok().map(|t| t.title)
}

/// What is asked of a deck as it is now.
#[derive(Clone, Copy)]
struct Stands<'a> {
    print: &'a str,
    book: Option<&'a Playbook>,
    web: &'a Web,
}

impl Stands<'_> {
    /// A run of the app's stands on `p`, as it was written or as it is now, on the deck as it is.
    fn proven(&self, p: &Play) -> bool {
        let on_it = |p: &Play| p.checked() && p.check.as_ref().is_some_and(|c| c.deck == self.print);
        let now = || self.book.and_then(|b| b.entry(&p.id)).filter(|now| keep_apply::same(now, p));
        !self.print.is_empty() && (on_it(p) || now().is_some_and(on_it))
    }
}

/// A record as it is gone through: from where the last report stopped.
struct Going<'a> {
    was: Option<&'a Reach>,
    from: i64,
    marks: Map<String, Mark>,
    unread: Vec<Unread>,
}

impl Going<'_> {
    /// Those of `all` that no report told, `at` giving each its number and its moment. None of a record that did not read, and it is said
    /// which parts of the report `hides` that.
    fn fresh<T>(
        &mut self,
        key: &str,
        from: &Place,
        hides: &[&str],
        all: Option<&Vec<T>>,
        at: fn(&T) -> (i32, i64),
    ) -> Vec<bool> {
        let held = self.was.and_then(|r| r.marks.0.iter().find(|(k, _)| k == key)).map(|(_, m)| m.clone());
        let mark = held.unwrap_or(Mark { n: i32::MIN, from: self.from, told: Vec::new() });
        let Some(all) = all else {
            self.unread(from, hides);
            self.marks.0.push((key.to_string(), mark));
            return Vec::new();
        };
        let end = all.iter().map(|e| at(e).0).max().unwrap_or(i32::MIN);
        // It ends before what was told of it: it is another file by the same name, and goes by the clock.
        let anew = Mark { n: i32::MIN, from: self.from, told: Vec::new() };
        let mark = if !all.is_empty() && end < mark.n { anew } else { mark };
        let fresh: Vec<bool> = all.iter().map(at).map(|(n, when)| n > mark.n && when >= mark.from).collect();
        // One that has long said nothing needs no mark: whatever it says next is after this report by the clock too.
        if fresh.contains(&true) || !mark.told.is_empty() || all.iter().any(|e| at(e).1 >= self.from) {
            self.marks.0.push((key.to_string(), Mark { n: end.max(mark.n), from: i64::MIN, told: mark.told }));
        }
        fresh
    }

    /// The numbers of `key`'s that were told and could be taken back, which are `now` from here on.
    fn told(&mut self, key: &str, now: impl FnOnce(&[i32]) -> Vec<i32>) -> Vec<i32> {
        let Some((_, mark)) = self.marks.0.iter_mut().find(|(k, _)| k == key) else { return Vec::new() };
        let now = now(&mark.told);
        std::mem::replace(&mut mark.told, now)
    }

    /// Whether anything of `key`'s was told of this deck before.
    fn told_of(&self, key: &str) -> bool {
        self.was.is_some_and(|r| r.marks.0.iter().any(|(k, m)| k == key && !m.told.is_empty()))
    }

    fn unread(&mut self, from: &Place, hides: &[&str]) {
        self.unread.push(Unread { from: from.clone(), hides: hides.iter().map(|h| (*h).to_string()).collect() });
    }
}

/// `deck`'s report, and how far it tells: `was` is how far the last one did.
#[must_use]
pub fn take(all: &Records, deck: &str, was: Option<&Reach>, here: &Here<'_>) -> (Report, Reach) {
    // A last one from a moment that has not come yet was made under another clock.
    let from = was.map(|r| r.to).filter(|to| *to <= here.now).unwrap_or(here.begun).min(here.now);
    let mut going = Going { was, from, marks: Map(Vec::new()), unread: Vec::new() };
    let mut report = Report {
        id: report::id(deck, here.on, here.now),
        deck: deck.to_string(),
        on: here.on.to_string(),
        on_name: here.name.to_string(),
        from,
        to: here.now,
        runs: Vec::new(),
        lines: Vec::new(),
        cost: Cost::default(),
        unread: Vec::new(),
        aims: Vec::new(),
    };
    let web = all.web();
    let stands = all.stands(deck, &web);
    for crew in all.told() {
        crew_told(crew, deck, (all, stands), &mut going, &mut report);
    }
    for campaign in all.campaigns.iter().filter(|c| c.deck == deck) {
        campaign_told(campaign, stands, &mut going, &mut report);
    }
    let mut settled = was.and_then(|r| r.settled.clone());
    for (_, tray) in all.trays.iter().filter(|(d, _)| d == deck) {
        let place = Place::new(TRAY, deck, 0);
        match tray {
            Some(tray) => {
                let (lines, now) = tray_told(tray, &place, settled.as_deref(), from, here.now);
                report.lines.extend(lines);
                settled = Some(now);
            }
            None => going.unread(&place, &[WAITS, ANSWERED, DROPPED]),
        }
    }
    for (_, book) in all.proposals.iter().filter(|(d, _)| d == deck) {
        let place = Place::new(PROPOSALS, deck, 0);
        let Some(book) = book else {
            going.unread(&place, &[WAITS]);
            continue;
        };
        let open = book.proposals.iter().filter(|p| p.state == OPEN);
        let items: Vec<Item> = open.map(|p| Item { name: name(&p.title), ..item(&p.id) }).collect();
        if !items.is_empty() {
            let whose = AI.to_string();
            report.lines.push(Line { items, whose, ..line(WAITS, "proposal", place, here.now) });
        }
    }
    let mut far = was.map(|r| r.goals.clone()).unwrap_or_default();
    for (_, book) in all.goals.iter().filter(|(d, _)| d == deck) {
        let place = Place::new(GOALS, deck, 0);
        let Some(book) = book else {
            going.unread(&place, &[GOAL, WAITS]);
            continue;
        };
        report.aims = aims(book, &far, from);
        far = Map(book.goals.iter().map(|(id, g)| (id.clone(), judge::progress(g).0)).collect());
        // What Ai said would prove a goal is there: whether it is reached is for the person to say.
        let met = || book.goals.iter().filter(|(_, g)| g.state == goal::MET);
        for theirs in [true, false] {
            let its = met().filter(|(_, g)| (g.by == goal::PERSON) == theirs);
            let items: Vec<Item> = its.map(|(id, g)| Item { name: name(&g.words), ..item(id) }).collect();
            if !items.is_empty() {
                let whose = if theirs { PERSON } else { APP }.to_string();
                report.lines.push(Line { items, whose, ..line(WAITS, GOAL, place.clone(), here.now) });
            }
        }
    }
    // As they came; what is of no moment, which waits or is left, stands where it is.
    report.lines.sort_by_key(|l| l.at);
    report.unread = going.unread;
    (report, Reach { to: here.now, marks: going.marks, settled, goals: far })
}

/// The goals of `book` that a night has something to say of, `far` being how far each was as the last report was made.
fn aims(book: &GoalBook, far: &Map<String, i32>, from: i64) -> Vec<Aim> {
    let one = |(id, g): (&String, &Goal)| {
        let (proven, of) = judge::progress(g);
        // One no report told of yet: what stood of it before this time began.
        let stood = || g.found.values().filter(|f| f.before || f.at < from).count();
        let before = far.0.iter().find(|(held, _)| held == id).map(|(_, n)| *n);
        let before = before.unwrap_or_else(|| i32::try_from(stood()).unwrap_or(i32::MAX)).min(of);
        let tried = g.tried.values().filter(|p| p.at >= from).count();
        let theirs = !g.outside.iter().any(|w| w == "next");
        let over = g.ended.as_ref().filter(|_| g.state != goal::OPEN);
        let told = g.by != goal::APP && g.state == goal::OPEN;
        let moved = tried > 0 || before != proven || over.is_some_and(|e| e.at >= from) || g.state == goal::MET;
        (told || moved).then(|| Aim {
            id: id.clone(),
            words: name(&g.words),
            by: g.by.clone(),
            before,
            proven,
            of,
            state: g.state.clone(),
            ended: over.map(|e| name(&e.why)).unwrap_or_default(),
            next: if theirs && g.state == goal::OPEN { name(&g.next) } else { String::new() },
            tried: i32::try_from(tried).unwrap_or(i32::MAX),
        })
    };
    let mut all: Vec<Aim> = book.goals.iter().filter_map(one).collect();
    // The person's own first.
    all.sort_by_key(|a| a.by == goal::APP);
    all
}

fn line(part: &str, what: &str, from: Place, at: i64) -> Line {
    Line {
        part: part.to_string(),
        what: what.to_string(),
        n: 0,
        items: Vec::new(),
        whose: APP.to_string(),
        outside: false,
        at,
        from,
        undoes: 0,
        by: String::new(),
        why: String::new(),
    }
}

fn item(id: &str) -> Item {
    Item { id: id.to_string(), how: String::new(), name: String::new(), proven: false }
}

fn crew_told(
    crew: &Crew,
    deck: &str,
    (all, stands): (&Records, Stands<'_>),
    going: &mut Going<'_>,
    report: &mut Report,
) {
    let place = |n: i32| Place::new(CREW, &crew.conversation, n);
    // What its agents wrote is told under each deck it is about.
    let key = format!("{}/wrote", crew.conversation);
    // Where they do not read, whose they are cannot be known, and no deck they may be of is told that there is nothing.
    let unknown = crew.writes.is_none() && (crew.may_be(deck) || going.told_of(&key));
    let hides: &[&str] = if unknown { &[CHANGED, UNDONE, DROPPED, WAITS] } else { &[] };
    let new = going.fresh(&key, &place(0), hides, crew.writes.as_ref(), |w| (w.n, w.at));
    let mine = |w: &CrewWrite| deck_of(&w.resource) == deck;
    let writes = || crew.writes.iter().flatten();
    for w in writes().zip(&new).filter(|(w, new)| **new && mine(w)).map(|(w, _)| w) {
        let part = if w.state == crew_review::UNDONE { DROPPED } else { CHANGED };
        report.lines.extend(wrote(w, part, stands, &place(w.n)).into_iter().map(|l| l.by_hand(took_back(w))));
    }
    // One that was told as changed and has been taken back since: it has no new number, and is told by the old one.
    let took = |told: &[i32]| -> Vec<i32> {
        let it = |w: &(&CrewWrite, &bool)| mine(w.0) && proven_alone::undoable(w.0) && (*w.1 || told.contains(&w.0.n));
        writes().zip(&new).filter(it).map(|(w, _)| w.n).collect()
    };
    if crew.writes.is_some() {
        let told = going.told(&key, took);
        for w in writes().filter(|w| w.state == crew_review::UNDONE && told.contains(&w.n)) {
            let lines = wrote(w, UNDONE, stands, &place(w.n));
            let back = |l: Line| Line { at: report.to, undoes: w.n, ..l }.by_hand(took_back(w));
            report.lines.extend(lines.into_iter().map(back));
        }
    }
    // One that the tray asks about waits there, and is told by its question.
    let tray = all.trays.iter().find(|(d, _)| d == deck).and_then(|(_, tray)| tray.as_ref());
    let open: Vec<_> = tray
        .map(|t| t.all().filter(|q| t.state(q) == State::Open).filter_map(|q| q.does.as_ref()).collect())
        .unwrap_or_default();
    let asked = |w: &CrewWrite| {
        let of = proven_alone::asked_of(&crew.conversation, w.n);
        open.iter().any(|deed| deed.kind == proven_alone::KIND && deed.of == of)
    };
    let waits = |w: &&CrewWrite| mine(w) && w.pending() && w.tainted() && !asked(w);
    let keeps: Vec<Item> = writes().filter(waits).map(|w| item(&w.n.to_string())).collect();
    if !keeps.is_empty() {
        report.lines.push(Line { items: keeps, outside: true, ..line(WAITS, "write", place(0), report.to) });
    }

    let at_home = crew.latest_home() == deck;
    for (file, log) in &crew.logs {
        let key = format!("{}/{file}", crew.conversation);
        // One that does not read is said where its story would be told, and nowhere else.
        let hides: &[&str] = if at_home { &[FAILED, LEFT, WAITS, SPENT] } else { &[] };
        let told = going.fresh(&key, &place(0), hides, log.as_ref(), |e| (e.seq, e.at));
        let Some(run) = crew.runs().find(|r| r.file == file) else { continue };
        let worked = told.contains(&true) || run.live || run.last && new.contains(&true);
        if worked && crew.home(run.s.profile.as_ref()) == deck {
            run_told(crew, &run, &told, going, report);
        }
    }
    going.unread.retain(|u| !u.hides.is_empty());
    if at_home {
        unseen(crew, all, going, report);
    }
}

fn run_told(crew: &Crew, run: &Whole<'_>, told: &[bool], going: &mut Going<'_>, report: &mut Report) {
    let place = || Place::new(CREW, &crew.conversation, 0);
    let s = &run.s;
    let name_of = run.file.strip_suffix(".jsonl").unwrap_or(run.file);
    let fresh: Vec<&CrewEntry> = run.entries.iter().zip(told).filter(|(_, new)| **new).map(|(e, _)| e).collect();
    let count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    let (how, why) = ended(s, run.live);
    report.runs.push(Run {
        from: place(),
        log: name_of.to_string(),
        begun: run.entries.first().map_or(0, |e| e.at),
        how: how.to_string(),
        why,
        tasks: count(s.tasks.len()),
        done: count(s.tasks.iter().filter(|t| t.state == TaskState::Done).count()),
    });
    for state in [TaskState::Failed, TaskState::Cancelled, TaskState::Stopped] {
        let its = s.tasks.iter().filter(|t| t.state == state && fresh.iter().any(|e| e.from == t.id));
        // Its name in this run: the next begins them again.
        let items: Vec<Item> = its.map(|t| item(&format!("{name_of}/{}", t.id))).collect();
        if !items.is_empty() {
            let at = fresh.last().map_or(report.to, |e| e.at);
            report.lines.push(Line { items, ..line(FAILED, state.word(), place(), at) });
        }
    }
    if run.last {
        // What cannot go on without the person.
        for (what, items) in asks(s, run.live, &crew.conversation) {
            if !items.is_empty() {
                report.lines.push(Line { items, ..line(WAITS, what, place(), report.to) });
            }
        }
    }
    // The person's own parts of the work, and no item Ai put to its plan. A part it ticked is not said to be done.
    let parts = s.profile.as_ref().map(|p| p.parts.clone()).unwrap_or_default();
    if !parts.is_empty() && !run.live {
        // The plan is the conversation's, and its latest run's.
        if let Some(plan) = crew.plan.as_ref().filter(|_| run.last) {
            let open = carry_on::open(&parts, plan);
            let left = parts.iter().filter(|p| open.iter().any(|o| o == crate::kotlin::trim(p)));
            let items: Vec<Item> = left.map(|p| Item { name: name(p), ..item(p) }).collect();
            if !items.is_empty() {
                let whose = PERSON.to_string();
                report.lines.push(Line { items, whose, ..line(LEFT, "part", place(), report.to) });
            }
        } else {
            going.unread(&place(), &[LEFT]);
        }
    }
    for e in fresh.iter().filter(|e| e.kind == crew_log::SPENT) {
        let tokens = [e.input, e.output, e.cache_read, e.cache_write].iter().any(|n| *n > 0);
        cost(&mut report.cost, e.cost_usd, false, tokens);
    }
}

/// What of a crew waits for the person: each agent that asks, its budget's question, and the whole of it where the app closed under it and
/// it is theirs to take up again.
fn asks(s: &CrewSnapshot, live: bool, conversation: &str) -> [(&'static str, Vec<Item>); 3] {
    let agents = s.active().filter(|t| t.waiting_on.is_some()).map(|t| item(&t.id)).collect();
    let budget = s.asking.iter().map(|_| item(BUDGET)).collect();
    let cut_off = !live && !s.over && s.limit.is_none();
    let goes_on = cut_off && s.tasks.iter().any(|t| t.state == TaskState::Stopped && t.resumable);
    [("agent", agents), (BUDGET, budget), (RUN, goes_on.then(|| item(conversation)).into_iter().collect())]
}

/// How a crew's run stands, and why where the app's own words say so. Any other words are its provider's or a model's, and stay in its log.
fn ended(s: &CrewSnapshot, live: bool) -> (&'static str, String) {
    let why = s.over_why.as_deref().filter(|why| report::is_reason(why)).unwrap_or_default().to_string();
    if s.over && why == carry_on::STOPPED {
        (STOPPED, String::new())
    } else if s.limit.is_some() || why == carry_on::SPENT {
        (BUDGET, String::new())
    } else if s.over {
        (OVER, why)
    } else if live {
        (WORKING, String::new())
    } else {
        (CUT_OFF, String::new())
    }
}

fn cost(of: &mut Cost, dollars: Option<f64>, plan: bool, spent: bool) {
    match dollars.filter(|d| d.is_finite() && *d >= 0.0) {
        Some(d) => of.dollars += d,
        None if plan => of.plan = of.plan.saturating_add(1),
        None if spent => of.unpriced = of.unpriced.saturating_add(1),
        None => {}
    }
}

/// What the conversation's runs changed where nothing keeps what it was: said by the tool and how often, which is all that is on record.
fn unseen(crew: &Crew, all: &Records, going: &mut Going<'_>, report: &mut Report) {
    let place = Place::new(TRACES, &crew.conversation, 0);
    let Some(traces) = &all.traces else { return going.unread(&place, &[UNSEEN]) };
    let window = report.from..report.to;
    let its = traces.iter().filter(|t| t.session == crew.conversation && window.contains(&t.ended));
    let calls: Vec<(&str, i64)> = its
        .flat_map(|t| t.tools.iter().map(move |call| (call, t.ended)))
        .filter(|(call, _)| !call.failed && !call.refused)
        .map(|(call, at)| (call.name.as_str(), at))
        .collect();
    let kept_by_none = UNREVIEWED.iter().filter(|(why, _)| *why == NONE_YET).flat_map(|(_, tools)| *tools);
    for tool in kept_by_none {
        let of: Vec<i64> = calls.iter().filter(|(name, _)| name == tool).map(|(_, at)| *at).collect();
        if let Some(at) = of.last() {
            let n = i32::try_from(of.len()).unwrap_or(i32::MAX);
            report.lines.push(Line { n, ..line(UNSEEN, tool, place.clone(), *at) });
        }
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

fn name(words: &str) -> String {
    one_line::flat(words, NAME)
}

fn how(change: &EntryChange) -> &'static str {
    match (&change.before, &change.after) {
        (None, _) => NEW,
        (_, None) => GONE,
        _ => OTHER,
    }
}

/// Entries of a playbook, a line for each kind of them. Where an entry's words may be somebody else's it has the name it had before them, or none.
fn plays(changes: &[EntryChange], outside: bool, stands: Stands<'_>, of: &Line) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    for c in changes {
        let (before, after) = (draft::play(c.before.as_deref()), draft::play(c.after.as_deref()));
        let what = after.as_ref().or(before.as_ref()).map_or("entry", |p| p.kind.word());
        let same = before.as_ref().zip(after.as_ref()).is_some_and(|(b, a)| keep_apply::same(b, a));
        let one = Item {
            id: c.id.clone(),
            how: if same { CHECKED } else { how(c) }.to_string(),
            name: if outside {
                stands.web.had(c)
            } else {
                after.as_ref().or(before.as_ref()).map_or_else(String::new, |p| name(&p.title))
            },
            proven: after.as_ref().is_some_and(|p| stands.proven(p)),
        };
        match out.iter_mut().find(|l| l.what == what) {
            Some(line) => line.items.push(one),
            None => out.push(Line { what: what.to_string(), items: vec![one], ..of.clone() }),
        }
    }
    out
}

/// What a write of an agent's changed, as lines of `part`.
/// Whose hand took a crew's write back, as its record says: nobody's where that names nobody, as with the person's own and with those of before
/// Claude's were written down as its own (B1800).
fn took_back(w: &CrewWrite) -> Hand {
    let claudes = w.state == crew_review::UNDONE && w.by_claude();
    if claudes { Hand::of_claude(&w.claudes_reason()) } else { Hand::default() }
}

/// The same of a draft of Heavy Swarm's.
fn reversed(e: &JournalEntry) -> Hand {
    if e.by.person == keep_journal::OPERATOR { Hand::of_claude(&one_line::flat(&e.why, WHY)) } else { Hand::default() }
}

fn wrote(w: &CrewWrite, part: &str, stands: Stands<'_>, place: &Place) -> Vec<Line> {
    let base = Line { whose: AI.to_string(), outside: w.tainted(), ..line(part, "", place.clone(), w.at) };
    let of = |what: &str, items: Vec<Item>| vec![Line { what: what.to_string(), items, ..base.clone() }];
    match w.kind.as_str() {
        crew_review::PLAYBOOK => plays(&w.entries, w.tainted(), stands, &base),
        crew_review::BOOK => {
            let (front, chapters): (Vec<_>, Vec<_>) = w.entries.iter().partition(|c| c.id.starts_with('@'));
            let called = |c: &EntryChange| {
                let words = c.after.as_deref().or(c.before.as_deref());
                if w.tainted() { stands.web.had(c) } else { title(words).map_or_else(String::new, |t| name(&t)) }
            };
            let one = |c: &&EntryChange| Item { how: how(c).to_string(), name: called(c), ..item(&c.id) };
            let mut out = Vec::new();
            if !chapters.is_empty() {
                out.extend(of("chapter", chapters.iter().map(one).collect()));
            }
            // Its title, its order, its names: one thing to the person, whatever its parts.
            if !front.is_empty() {
                out.extend(of("front", vec![Item { how: OTHER.to_string(), ..item("@front") }]));
            }
            out
        }
        crew_review::MEMORY => {
            // A note is its own words, so its id is their print, and its name would be the whole of it.
            let one = |how: &str, words: &String| Item { how: how.to_string(), ..item(&sha256::hex_text(words)[..16]) };
            let gone = w.removed.iter().map(|t| one(GONE, t));
            of("note", gone.chain(w.added.iter().map(|t| one(NEW, t))).collect())
        }
        _ => {
            let change = EntryChange { id: w.path.clone(), before: w.before.clone(), after: w.after.clone() };
            of("file", vec![Item { how: how(&change).to_string(), ..item(&w.path) }])
        }
    }
}

fn campaign_told(c: &Campaign, stands: Stands<'_>, going: &mut Going<'_>, report: &mut Report) {
    let place = |n: i32| Place::new(SWARM, &c.id, n);
    let logged =
        going.fresh(&format!("{}/log", c.id), &place(0), &[DROPPED, LEFT, WAITS, SPENT], c.log.as_ref(), |e| {
            (e.n, e.at)
        });
    let hides = [CHANGED, UNDONE, DROPPED, WAITS];
    let decided = going.fresh(&format!("{}/journal", c.id), &place(0), &hides, c.journal.as_ref(), |e| (e.n, e.at));
    let journal: &[JournalEntry] = c.journal.as_deref().unwrap_or_default();
    let new = |n: i32| journal.iter().zip(&decided).any(|(e, new)| e.n == n && *new);

    let mut held: Vec<Item> = Vec::new();
    for e in keep_journal::standing(journal) {
        let base = |part: &str| Line {
            whose: AI.to_string(),
            outside: e.outside_sourced(),
            ..line(part, "draft", place(e.n), e.at)
        };
        // A draft that is in no store stays on its desk, its title with it: the report goes to every device ([`draft_name`]).
        let draft = || vec![item(&e.draft)];
        // The Keep it takes back, where there was one.
        let kept = journal.iter().rfind(|k| k.draft == e.draft && k.n < e.n && k.outcome == JournalOutcome::Kept);
        match e.outcome {
            JournalOutcome::Held => held.extend(draft()),
            JournalOutcome::Kept if new(e.n) => {
                report.lines.extend(plays(&e.undo, e.outside_sourced(), stands, &base(CHANGED)));
            }
            JournalOutcome::Undone if new(e.n) => match kept.filter(|k| !new(k.n)) {
                Some(k) => {
                    let lines = plays(&k.undo, e.outside_sourced(), stands, &base(UNDONE));
                    report.lines.extend(lines.into_iter().map(|l| Line { undoes: k.n, ..l }.by_hand(reversed(e))));
                }
                None => report.lines.push(Line { items: draft(), ..base(DROPPED) }.by_hand(reversed(e))),
            },
            JournalOutcome::Refused if new(e.n) => report.lines.push(Line { items: draft(), ..base(DROPPED) }),
            _ => {}
        }
    }
    if !held.is_empty() {
        let whose = AI.to_string();
        report.lines.push(Line { items: held, whose, ..line(WAITS, "draft", place(0), report.to) });
    }

    let Some(log) = &c.log else { return };
    let view = campaign_log::fold(log, &|_| String::new());
    let count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    if view.state == campaign::RUNNING || logged.contains(&true) || decided.contains(&true) {
        report.runs.push(Run {
            from: place(0),
            log: String::new(),
            begun: log.first().map_or(0, |e| e.at),
            how: match view.state {
                campaign::RUNNING => WORKING,
                campaign::PAUSED => PAUSED,
                _ => STOPPED,
            }
            .to_string(),
            why: String::new(),
            tasks: count(view.units.len()),
            done: count(view.units.iter().filter(|u| u.state == campaign_log::UNIT_ENDED).count()),
        });
    }
    if view.state == campaign::PAUSED {
        report.lines.push(Line { items: vec![item(&c.id)], ..line(WAITS, RUN, place(0), report.to) });
    }
    let turned = |e: &CampaignEntry| {
        let turns = |x: &&CampaignEntry| x.part == e.part && [kinds::RESTS, kinds::WAKES].contains(&x.kind.as_str());
        log.iter().filter(turns).any(|x| x.n > e.n)
    };
    for (e, _) in log.iter().zip(&logged).filter(|(e, new)| **new && e.kind == kinds::RESTS && !turned(e)) {
        let words = name(e.why.strip_suffix(rests::SO).unwrap_or(&e.part));
        let items = vec![Item { name: words, ..item(&e.part) }];
        report.lines.push(Line { items, ..line(DROPPED, "part", place(e.n), e.at) });
    }
    let queued: Vec<Item> = view.queued().map(|u| item(&u.unit)).collect();
    if !queued.is_empty() {
        report.lines.push(Line { items: queued, ..line(LEFT, "unit", place(0), report.to) });
    }
    for (e, _) in log.iter().zip(&logged).filter(|(e, new)| **new && e.kind == kinds::SPENT) {
        cost(&mut report.cost, e.dollars, e.plan, true);
    }
}

/// What a tray says now, and which of its answers and dropped questions are told with it: those not in `settled`, or where there was no tray
/// before, those of the time from `from` up to `to`.
fn tray_told(tray: &Tray, place: &Place, settled: Option<&[String]>, from: i64, to: i64) -> (Vec<Line>, Vec<String>) {
    // One asked after reading outside is not read out until the person has answered it.
    let one =
        |q: &Question| Item { name: if q.outside.is_empty() { name(&q.claim) } else { String::new() }, ..item(&q.id) };
    let (mut yes, mut no, mut dropped, mut now) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for q in tray.all() {
        let (at, kind) = match tray.state(q) {
            State::Yes => (tray.answer(q).map(|a| a.at), &mut yes),
            State::No => (tray.answer(q).map(|a| a.at), &mut no),
            State::Dropped => (q.events.iter().rev().find(|e| e.kind == tray::DROPPED).map(|e| e.at), &mut dropped),
            State::Open => continue,
        };
        let Some(at) = at else { continue };
        let key = format!("{}@{at}", q.id);
        if settled.map_or_else(|| (from..to).contains(&at), |told| !told.contains(&key)) {
            kind.push(one(q));
        }
        now.push(key);
    }
    let waiting = tray.open().into_iter().map(one).collect();
    let all =
        [(WAITS, "question", waiting), (ANSWERED, "yes", yes), (ANSWERED, "no", no), (DROPPED, "question", dropped)];
    let lines = all.into_iter().filter(|(_, _, items)| !items.is_empty());
    let whose = || AI.to_string();
    (
        lines
            .map(|(part, what, items)| Line { items, whose: whose(), ..line(part, what, place.clone(), to) })
            .collect(),
        now,
    )
}

/// What stands now, by this device's own records (`all`, on the device `here`), of what a report says: for [`super::telling::together`].
#[must_use]
pub fn now(all: &Records, here: &str, asked: &Asked<'_>) -> Now {
    let Asked { deck, on, line, id } = *asked;
    let place = &line.from;
    let of = |waits: bool| if waits { Now::Waits } else { Now::Settled };
    if place.kind == TRAY {
        let tray = all.trays.iter().find(|(d, _)| d == deck).and_then(|(_, tray)| tray.as_ref());
        let q = tray.and_then(|t| t.get(id).map(|q| t.state(q)));
        return q.map_or(Now::Unknown, |state| of(state == State::Open));
    }
    if place.kind == PROPOSALS {
        let book = all.proposals.iter().find(|(d, _)| d == deck).and_then(|(_, book)| book.as_ref());
        return book.map_or(Now::Unknown, |b| of(b.by_id(id).is_some_and(|p| p.state == OPEN)));
    }
    if place.kind == GOALS {
        let book = all.goals.iter().find(|(d, _)| d == deck).and_then(|(_, book)| book.as_ref());
        return book.map_or(Now::Unknown, |b| of(b.goals.get(id).is_some_and(|g| g.state == goal::MET)));
    }
    if on != here {
        return Now::Unknown;
    }
    if place.kind == SWARM {
        let campaign = all.campaigns.iter().find(|c| c.id == place.of);
        if line.what == RUN {
            let log = campaign.and_then(|c| c.log.as_ref());
            return log
                .map_or(Now::Unknown, |log| of(campaign_log::fold(log, &|_| String::new()).state == campaign::PAUSED));
        }
        let Some(journal) = campaign.and_then(|c| c.journal.as_ref()) else { return Now::Unknown };
        let draft =
            if place.n > 0 { journal.iter().find(|e| e.n == place.n).map(|e| e.draft.as_str()) } else { Some(id) };
        let standing = keep_journal::standing(journal).into_iter().find(|e| Some(e.draft.as_str()) == draft);
        return match standing {
            None => Now::Unknown,
            Some(e) if e.outcome == JournalOutcome::Undone && e.n > place.n => Now::Undone(reversed(e)),
            Some(e) => of(e.outcome == JournalOutcome::Held),
        };
    }
    let Some(crew) = all.crews.iter().find(|c| place.kind == CREW && c.conversation == place.of) else {
        return Now::Unknown;
    };
    if ["agent", BUDGET, RUN].contains(&line.what.as_str()) {
        let Some(run) = crew.runs().find(|r| r.last) else { return Now::Unknown };
        let asks = asks(&run.s, run.live, &crew.conversation);
        return of(asks.iter().any(|(what, items)| *what == line.what && items.iter().any(|i| i.id == id)));
    }
    let n = if place.n > 0 { Some(place.n) } else { id.parse().ok() };
    match crew.writes.as_ref().and_then(|all| all.iter().find(|w| Some(w.n) == n)) {
        None => Now::Unknown,
        Some(w) if w.state == crew_review::UNDONE => Now::Undone(took_back(w)),
        Some(w) => of(w.pending() && w.tainted()),
    }
}

/// What the draft `id` of a report's `line` is called, by this device's own journal (`all`); empty where that does not say, or where its words may be
/// somebody else's.
#[must_use]
pub fn draft_name(all: &Records, line: &Line, id: &str) -> String {
    let campaign = all.campaigns.iter().find(|c| (SWARM, &c.id) == (line.from.kind.as_str(), &line.from.of));
    let of = campaign.and_then(|c| c.journal.as_ref()).and_then(|all| all.iter().rev().find(|e| e.draft == id));
    of.filter(|e| !e.outside_sourced()).map(|e| name(&e.title)).unwrap_or_default()
}

/// The decks a report is due for, each with when what it tells of began: one whose run ended, was paused, or was left as the app closed, and
/// that no report of this device's has told of; and one whose campaign goes on, once a morning (`morning`, the latest there was), where it
/// brought anything since. A conversation the person has with a few helpers of Ai's is no night, and is told with the next one that is.
///
/// What had ended before this device first looked ([`Own::since`]) is history, and is due nothing.
#[must_use]
pub fn due(all: &Records, own: &Own, morning: i64) -> Vec<(String, i64)> {
    let mut out: Vec<(String, i64)> = Vec::new();
    let mut is_due = |deck: String, begun: i64| match out.iter_mut().find(|(d, _)| *d == deck) {
        Some(held) => held.1 = held.1.min(begun),
        None => out.push((deck, begun)),
    };
    // Its last word, by its number and its moment, is told where the mark has it, or where that was let go of as it had long said nothing.
    let told = |deck: &str, key: &str, (n, at): (i32, i64)| {
        let Some(reach) = own.reach(deck) else { return false };
        reach.marks.0.iter().find(|(k, _)| k == key).map_or(at < reach.to, |(_, m)| n <= m.n)
    };
    for crew in all.told() {
        for run in crew.runs().filter(|r| r.s.profile.is_some() && !r.live) {
            let (Some(first), Some(last)) = (run.entries.first(), run.entries.last()) else { continue };
            if last.at < own.since {
                continue;
            }
            let wrote = crew.writes.iter().flatten().filter(|w| w.at >= first.at).map(|w| deck_of(&w.resource));
            let key = format!("{}/{}", crew.conversation, run.file);
            for deck in distinct(wrote.chain([crew.home(run.s.profile.as_ref())])) {
                if !told(&deck, &key, (last.seq, last.at)) {
                    is_due(deck, first.at);
                }
            }
        }
    }
    for c in &all.campaigns {
        let Some(log) = &c.log else { continue };
        // What was decided is not known: that too is something to be told of a morning.
        let unread = c.journal.is_none();
        let journal = c.journal.as_deref().unwrap_or_default();
        let Some(first) = log.first() else { continue };
        let (in_log, in_journal) = (format!("{}/log", c.id), format!("{}/journal", c.id));
        let from = own.reach(&c.deck).map_or(first.at.max(own.since), |r| r.to);
        let due = if campaign_log::fold(log, &|_| String::new()).state == campaign::RUNNING {
            // From one morning to the next, where a unit ended or a draft was decided.
            let ended = log.iter().filter(|e| e.kind == kinds::UNIT_ENDED).map(|e| (&in_log, (e.n, e.at)));
            let decided = keep_journal::decisions(journal).map(|e| (&in_journal, (e.n, e.at)));
            let mut new = ended.chain(decided).filter(|(key, e)| e.1 >= own.since && !told(&c.deck, key, *e));
            from < morning && (unread || new.next().is_some())
        } else {
            let turns = [kinds::PAUSED, kinds::STOPPED];
            let last = log.iter().rfind(|e| turns.contains(&e.kind.as_str()));
            last.is_some_and(|e| e.at >= own.since && !told(&c.deck, &in_log, (e.n, e.at)))
        };
        if due {
            is_due(c.deck.clone(), from);
        }
    }
    out
}
