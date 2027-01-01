//! What the person reads: several reports laid into one page, and the app's words for it. The words of others stand beside them, quoted.

use super::report::{
    AI, ANSWERED, Aim, BUDGET, CHANGED, CHECKED, CREW, CUT_OFF, Cost, DROPPED, FAILED, GOAL, GOALS, GONE, Item, LEFT,
    Line, NEW, OTHER, OVER, PARTS, PAUSED, PERSON, PROPOSALS, Place, RUN, Report, Run, SPENT, STOPPED, SWARM, TRAY,
    UNDONE, UNSEEN, WAITS, WORKING,
};
use crate::ai::goal::record as goal;
use crate::ai::web::one_line;
use crate::ai::{distinct, double_to_long};

/// How many of a thing the night brought.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    /// So many.
    Exactly(usize),
    /// So many, and there may be more: a record that would have said did not read.
    AtLeast(usize),
    /// None that can be seen, and a record that would have said did not read. Never none.
    Unknown,
}

/// One thing on the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The deck.
    pub deck: String,
    /// The id of the device whose record it is.
    pub on: String,
    /// The report it is out of.
    pub report: String,
    /// The line it is out of, without its items.
    pub line: Line,
    /// It; none where only their number is known.
    pub item: Option<Item>,
    /// The records before that one that had a part in it, the oldest first.
    pub also: Vec<Place>,
}

/// What a page asks of what stands now.
#[derive(Debug, Clone, Copy)]
pub struct Asked<'a> {
    /// The deck.
    pub deck: &'a str,
    /// The device whose record it is, by its id.
    pub on: &'a str,
    /// The line.
    pub line: &'a Line,
    /// The thing of it.
    pub id: &'a str,
}

/// How a thing of a report stands now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Now {
    /// This device has no record that says: it is as it was written.
    Unknown,
    /// It waits for the person.
    Waits,
    /// It waits for nobody: it was answered, kept, or let go.
    Settled,
    /// It was taken back.
    Undone,
}

impl Row {
    /// Its name, quoted, or nothing.
    #[must_use]
    pub fn name(&self) -> String {
        let name = self.item.as_ref().map(|i| i.name.as_str()).filter(|n| !n.is_empty());
        name.map(|n| one_line::quoted(n, one_line::MAX)).unwrap_or_default()
    }
}

/// What opens a line's record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opens {
    /// This device.
    Here,
    /// The device it was made on, and no other.
    There,
    /// A newer version of the app.
    Newer,
}

/// Whether the device `here` can open `place` of a report made on `on`. A question and a proposal are on every device; a log is where the run was.
#[must_use]
pub fn opens(place: &Place, on: &str, here: &str) -> Opens {
    match place.file() {
        None => Opens::Newer,
        Some(_) if [TRAY, PROPOSALS, GOALS].contains(&place.kind.as_str()) || on == here => Opens::Here,
        Some(_) => Opens::There,
    }
}

/// Several reports as one page.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Page {
    /// When the time it tells of began.
    pub from: i64,
    /// And ended.
    pub to: i64,
    /// The runs, each once and as it last stood, with the name of its device.
    pub runs: Vec<(Run, String)>,
    /// What they brought.
    pub rows: Vec<Row>,
    /// What they cost.
    pub cost: Cost,
    /// The parts something that did not read would have spoken in.
    pub hidden: Vec<String>,
    /// What did not read, each with the name of its device.
    pub unread: Vec<(Place, String)>,
    /// The goals, by their deck, as they last stood.
    pub aims: Vec<(String, Aim)>,
    /// The devices whose reports are among them and that are not this one, by their names, each once.
    pub others: Vec<String>,
    /// Which other device each of [`Self::aims`] is told by; none for this one's own.
    pub told: Vec<Option<String>>,
    /// The writes among what changed that wait for the person's yes now, as this device knows: each by its device, its crew and its number.
    pub asked: Vec<(String, String, i32)>,
    /// Lines of a newer version, which this one cannot say.
    pub newer: usize,
}

/// A goal as a report has it: the device's id, the deck, it, and by which other device it is told.
type Told<'a> = (&'a str, &'a str, Aim, Option<String>);

/// What became of one thing that was changed twice: none where it is as it was before both.
fn then(first: &str, second: &str) -> Option<&'static str> {
    match (first, second) {
        (NEW, GONE) => None,
        (NEW, _) => Some(NEW),
        (_, GONE) => Some(GONE),
        (CHECKED, CHECKED) => Some(CHECKED),
        _ => Some(OTHER),
    }
}

/// `reports` as one page, in whatever order they are given. `now` says how a thing stands since they were written, as far as this device knows
/// ([`super::taking::now`]).
#[must_use]
pub fn together(reports: &[&Report], now: &dyn Fn(&Asked<'_>) -> Now) -> Page {
    together_on(reports, None, now)
}

/// [`together`], on the device `here`: what another one says is said with that one's name. A report speaks for its own device and for no other:
/// what one says was undone, taken out or is over moves nothing that another says.
#[must_use]
pub fn together_on(reports: &[&Report], here: Option<&str>, now: &dyn Fn(&Asked<'_>) -> Now) -> Page {
    let other = |r: &Report| here.is_some_and(|here| r.on != here).then(|| r.on_name.clone());
    let mut all: Vec<&Report> = Vec::new();
    for r in reports {
        if !all.iter().any(|a| a.id == r.id && a.deck == r.deck) {
            all.push(r);
        }
    }
    all.sort_by(|a, b| a.to.cmp(&b.to).then_with(|| crate::kotlin::compare(&a.id, &b.id)));
    let mut page = Page {
        from: all.iter().map(|r| r.from).min().unwrap_or(0),
        to: all.iter().map(|r| r.to).max().unwrap_or(0),
        hidden: distinct(all.iter().flat_map(|r| r.hidden())),
        others: distinct(all.iter().filter_map(|r| other(r))),
        unread: distinct(all.iter().flat_map(|r| r.unread.iter().map(|u| (u.from.clone(), r.on_name.clone())))),
        ..Page::default()
    };
    // What was taken back is taken out before anything is laid together: of two that changed one thing the other stands.
    let undone: Vec<(&str, &Place, i32)> = all
        .iter()
        .flat_map(|r| r.lines.iter().map(move |l| (r.on.as_str(), l)))
        .filter(|(_, l)| l.part == UNDONE)
        .map(|(on, l)| (on, &l.from, l.undoes))
        .collect();
    let taken_back = |r: &Report, l: &Line| {
        undone.iter().any(|(on, p, n)| (*on, &p.kind, &p.of, *n) == (r.on.as_str(), &l.from.kind, &l.from.of, l.from.n))
    };
    // Each with its device's id: two may have one name.
    let mut runs: Vec<(&str, &Run, &str)> = Vec::new();
    let mut goals: Vec<Told<'_>> = Vec::new();
    for (at, r) in all.iter().enumerate() {
        for run in &r.runs {
            runs.retain(|(on, held, _)| (*on, &held.from, &held.log) != (r.on.as_str(), &run.from, &run.log));
            runs.push((&r.on, run, &r.on_name));
        }
        page.cost.dollars += r.cost.dollars;
        page.cost.plan = page.cost.plan.saturating_add(r.cost.plan);
        page.cost.unpriced = page.cost.unpriced.saturating_add(r.cost.unpriced);
        for aim in &r.aims {
            // How far it was before the page's first report of it, and how far it is since the last.
            let is = |(on, d, a, _): &Told<'_>| *on == r.on && *d == r.deck && a.id == aim.id;
            let first = goals.iter().find(|g| is(g)).map(|(_, _, a, _)| (a.before, a.tried));
            let (before, tried) = first.map_or((aim.before, aim.tried), |(b, t)| (b, t.saturating_add(aim.tried)));
            goals.retain(|g| !is(g));
            goals.push((&r.on, &r.deck, Aim { before, tried, ..aim.clone() }, other(r)));
        }
        // What waits and what is left is as its device last said it.
        let last = !all[at + 1..].iter().any(|later| later.deck == r.deck && later.on == r.on);
        for line in &r.lines {
            match line.part.as_str() {
                WAITS | LEFT if !last => {}
                part if !PARTS.contains(&part) => page.newer += 1,
                CHANGED if taken_back(r, line) => {}
                CHANGED if now(&Asked { deck: &r.deck, on: &r.on, line, id: "" }) == Now::Undone => {
                    page.lay(r, &Line { part: UNDONE.to_string(), ..line.clone() }, now);
                }
                CHANGED
                    if line.from.kind == CREW
                        && now(&Asked { deck: &r.deck, on: &r.on, line, id: "" }) == Now::Waits =>
                {
                    page.asked.push((r.on.clone(), line.from.of.clone(), line.from.n));
                    page.lay(r, line, now);
                }
                _ => page.lay(r, line, now),
            }
        }
    }
    page.runs = runs.into_iter().map(|(_, run, name)| (run.clone(), name.to_string())).collect();
    page.told = goals.iter().map(|(.., by)| by.clone()).collect();
    page.aims = goals.into_iter().map(|(_, deck, aim, _)| (deck.to_string(), aim)).collect();
    page
}

impl Page {
    fn lay(&mut self, r: &Report, line: &Line, now: &dyn Fn(&Asked<'_>) -> Now) {
        let bare = Line { items: Vec::new(), ..line.clone() };
        let row = |item: Option<Item>| Row {
            deck: r.deck.clone(),
            on: r.on.clone(),
            report: r.id.clone(),
            line: bare.clone(),
            item,
            also: Vec::new(),
        };
        if line.items.is_empty() {
            self.rows.push(row(None));
            return;
        }
        for item in &line.items {
            let stands = || now(&Asked { deck: &r.deck, on: &r.on, line, id: &item.id });
            if line.part == WAITS && ![Now::Waits, Now::Unknown].contains(&stands()) {
                continue;
            }
            // A thing of a deck's is one in every record of a device; a draft, a write and a task are of the record they stand in. What waits on
            // every device stands once where two say the same of it.
            let own = [CHANGED, UNDONE].contains(&line.part.as_str());
            let shared = [TRAY, PROPOSALS, GOALS].contains(&line.from.kind.as_str());
            let same = |held: &Row| {
                let ours = held.on == r.on;
                let alike = || {
                    held.item.as_ref().is_some_and(|i| i.name == item.name)
                        && (&held.line.whose, held.line.outside) == (&line.whose, line.outside)
                };
                let place = if ours { own || shared || held.line.from.of == line.from.of } else { shared && alike() };
                let of = (&held.deck, &held.line.part, &held.line.what) == (&r.deck, &line.part, &line.what);
                place && of && held.item.as_ref().is_some_and(|i| i.id == item.id)
            };
            let Some(at) = self.rows.iter().position(same) else {
                self.rows.push(row(Some(item.clone())));
                continue;
            };
            let Row { item: held, line: earlier, mut also, .. } = self.rows.remove(at);
            let before = held.map(|i| i.how).unwrap_or_default();
            if earlier.from != line.from {
                also.push(earlier.from);
            }
            let how = if line.part == CHANGED {
                then(&before, &item.how).map(str::to_string)
            } else {
                Some(item.how.clone())
            };
            if let Some(how) = how {
                self.rows.push(Row { also, ..row(Some(Item { how, ..item.clone() })) });
            }
        }
    }

    /// Whether the time brought nothing at all, as far as every record says, whatever it cost.
    #[must_use]
    pub fn is_quiet(&self) -> bool {
        let said = !self.rows.is_empty() || !self.aims.is_empty() || !self.hidden.is_empty() || !self.unread.is_empty();
        !said && self.newer == 0
    }

    /// Whether its runs are told of: of a night that brought nothing, one that simply ended is no news.
    #[must_use]
    pub fn tells_runs(&self) -> bool {
        let ended = |(run, _): &(Run, String)| run.how == OVER && run.why.is_empty();
        !self.runs.iter().all(|run| self.is_quiet() && ended(run))
    }

    /// The things of `part`.
    pub fn of<'a>(&'a self, part: &'a str) -> impl Iterator<Item = &'a Row> {
        self.rows.iter().filter(move |r| r.line.part == part)
    }

    /// How many of `part` there are.
    #[must_use]
    pub fn count(&self, part: &str) -> Count {
        let n = self.of(part).map(|r| r.item.as_ref().map_or_else(|| r.line.count(), |_| 1)).sum();
        match (n, self.hidden.iter().any(|h| h == part)) {
            (n, false) => Count::Exactly(n),
            (0, true) => Count::Unknown,
            (n, true) => Count::AtLeast(n),
        }
    }
}

/// One and many of a thing, as it is said.
fn noun(what: &str) -> (&'static str, &'static str) {
    match what {
        "line" => ("line of play", "lines of play"),
        "decision" => ("decision", "decisions"),
        "card" => ("card note", "card notes"),
        "matchup" => ("matchup", "matchups"),
        "principle" => ("principle", "principles"),
        "ruling" => ("ruling", "rulings"),
        "chapter" => ("chapter", "chapters"),
        "front" => ("guide\u{2019}s front", "guides\u{2019} fronts"),
        "note" => ("note", "notes"),
        "file" => ("file", "files"),
        "draft" => ("draft", "drafts"),
        "write" => ("change that read outside the app", "changes that read outside the app"),
        "question" => ("question", "questions"),
        "part" => ("part", "parts"),
        "proposal" => ("proposal", "proposals"),
        "agent" => ("agent that needs your answer", "agents that need your answer"),
        RUN => ("run to take up again", "runs to take up again"),
        BUDGET => ("budget to decide on", "budgets to decide on"),
        GOAL => ("goal to call reached or not", "goals to call reached or not"),
        "unit" => ("piece of work", "pieces of work"),
        _ => ("other thing", "other things"),
    }
}

/// So many of a thing, as the page says it.
#[must_use]
pub fn some(n: usize, what: &str) -> String {
    let (one, many) = noun(what);
    format!("{n} {}", if n == 1 { one } else { many })
}

fn counted<'a>(rows: impl Iterator<Item = &'a Row>) -> String {
    let mut of: Vec<(&str, usize, usize)> = Vec::new();
    for r in rows {
        let n = r.item.as_ref().map_or_else(|| r.line.count(), |_| 1);
        let proven = usize::from(r.item.as_ref().is_some_and(|i| i.proven && i.how != GONE));
        match of.iter_mut().find(|(what, ..)| *what == r.line.what) {
            Some(held) => (held.1, held.2) = (held.1 + n, held.2 + proven),
            None => of.push((&r.line.what, n, proven)),
        }
    }
    let one = |(what, n, proven): &(&str, usize, usize)| {
        let proven = if *proven == 0 { String::new() } else { format!(" ({proven} proven by a run)") };
        format!("{}{proven}", some(*n, what))
    };
    of.iter().map(one).collect::<Vec<_>>().join(", ")
}

/// An id as the engine makes them (`t12`), or in quotation marks where it is of any other form: a file may say what it likes.
fn as_engines(id: &str) -> String {
    let digits = id.strip_prefix('t').unwrap_or(id);
    let own = (1..=9).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit());
    if own { id.to_string() } else { one_line::quoted(id, 60) }
}

/// One of a thing, with a capital: "A line", "An agent that needs your answer".
fn one(what: &str) -> String {
    let (one, _) = noun(what);
    let an = if one.starts_with(['a', 'e', 'i', 'o', 'u']) { "An" } else { "A" };
    format!("{an} {one}")
}

impl Row {
    /// What stands for it where it has no name to show.
    fn nameless(&self) -> String {
        let id = self.item.as_ref().map(|i| i.id.as_str()).unwrap_or_default();
        match (self.line.part.as_str(), self.line.what.as_str()) {
            (UNSEEN, tool) => changes(tool).map_or_else(|| "Something else".to_string(), capital),
            // Its own name in the run's log.
            (FAILED, _) => format!("Agent {}", as_engines(id.rsplit('/').next().unwrap_or(id))),
            (WAITS, "agent") => format!("Agent {}", as_engines(id)),
            // Many may stand in a row: each by the number its record has it under.
            (WAITS, "write") => format!("Change {}, which read outside the app", as_engines(id)),
            (_, "front") => "The guide\u{2019}s front".to_string(),
            (_, what) if self.line.outside => format!("{}, written after reading outside the app", one(what)),
            (_, what) => one(what),
        }
    }

    /// What became of it, in a word or two.
    fn became(&self) -> Option<&'static str> {
        let item = self.item.as_ref()?;
        match (self.line.part.as_str(), self.line.what.as_str(), item.how.as_str()) {
            (ANSWERED, "yes", _) => Some("you said yes"),
            (ANSWERED, ..) => Some("you said no"),
            (WAITS | LEFT | FAILED, ..) | (.., "") => None,
            (.., NEW) => Some("new"),
            (.., GONE) => Some("taken out"),
            (.., CHECKED) => Some("run again, its words as they were"),
            _ => Some("changed"),
        }
    }

    /// It as the page lists it: what it is called, quoted where somebody named it, and what is to be known of it: what it is, what became of
    /// it, and whose words the name is in. `assistant` is what Ai is called.
    #[must_use]
    pub fn words(&self, assistant: &str) -> (String, Vec<String>) {
        let name = Some(self.name()).filter(|n| !n.is_empty());
        // One written after reading outside has the name it had before, whoever gave it that.
        let outside = self.line.outside && name.is_some();
        let whose = match self.line.whose.as_str() {
            _ if outside => Some("the name it had before".to_string()),
            AI if name.is_some() => Some(format!("{assistant}\u{2019}s name for it")),
            PERSON if name.is_some() => Some("your words".to_string()),
            _ => None,
        };
        let kind = name.is_some().then(|| noun(&self.line.what).0.to_string());
        let proven = self.item.as_ref().filter(|i| i.proven && i.how != GONE).map(|_| "proven by a run".to_string());
        let read = outside.then(|| "written after reading outside the app".to_string());
        let quiet = kind.into_iter().chain(self.became().map(str::to_string)).chain(read).chain(proven).chain(whose);
        (name.unwrap_or_else(|| self.nameless()), quiet.collect())
    }

    /// Where its record is, for one who cannot `opens` it with a press.
    #[must_use]
    pub fn elsewhere(&self, opens: Opens) -> Option<String> {
        match (opens, self.line.from.kind.as_str()) {
            (Opens::There, _) => Some("Its record is on that device.".to_string()),
            (Opens::Newer, _) => Some("Its record is a newer version\u{2019}s.".to_string()),
            (Opens::Here, PROPOSALS) => Some("Apply and Not now stand in the conversation it was made in.".to_string()),
            (Opens::Here, GOALS | CREW | SWARM | TRAY) => None,
            (Opens::Here, _) => self.line.from.file().map(|file| format!("ai/{file}")),
        }
    }
}

fn capital(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

/// Whether what stands under a sentence of `part`'s is listed one by one.
#[must_use]
pub fn lists(part: &str) -> bool {
    [CHANGED, UNDONE, UNSEEN, DROPPED, WAITS, ANSWERED, FAILED, LEFT].contains(&part)
}

/// A run in a sentence; `begun` is when it began, in words.
#[must_use]
pub fn ran(run: &Run, begun: &str) -> String {
    let what = if run.from.kind == SWARM { "Heavy Swarm" } else { "A swarm" };
    let tasks = match run.tasks {
        0 => String::new(),
        all => format!(" {} of {all} pieces of work ended done.", run.done),
    };
    let stands = stands(run);
    // Its reason may be a sentence with an end of its own.
    let end = if stands.ends_with(['.', '!', '?', '\u{2026}']) { "" } else { "." };
    format!("{what} from {begun}: {stands}{end}{tasks}")
}

/// What a tool changes of which nothing keeps what it was; none for one that is not of those.
#[must_use]
pub fn changes(tool: &str) -> Option<&'static str> {
    Some(match tool {
        "set_groups" => "groups",
        "rename_deck" => "a deck\u{2019}s name",
        "save_deck" => "a deck saved",
        "delete_deck" => "a deck deleted",
        "set_siding_plan" => "siding plans",
        "new_deck" => "a new deck",
        "import_deck" | "import_ygopro_deck" => "a deck brought in",
        "create_web" => "a new web",
        "add_deck_to_web" | "set_web_entry" | "remove_from_web" => "a web\u{2019}s decks",
        "set_web_notes" => "a web\u{2019}s notes",
        "delete_web" => "a web deleted",
        "set_setting" => "settings",
        "set_event" => "the event",
        "log_game" => "games logged",
        "drill" => "drills",
        "present_edit" => "a presentation",
        "duel_combo" => "combos",
        "duel_ruling" => "house rulings",
        "mapper_preset" => "the Mapper\u{2019}s presets",
        "fx_target" => "the goldfish\u{2019}s targets",
        "brain_hypothesis" => "hypotheses",
        "shootout_judge" => "hands judged",
        "shootout_rubric" => "Shootout\u{2019}s rubric",
        "shootout_priors" => "Shootout\u{2019}s first reading",
        _ => return None,
    })
}

fn unseen_of(page: &Page) -> String {
    let mut of: Vec<(&str, usize)> = Vec::new();
    for r in page.of(UNSEEN) {
        let what = changes(&r.line.what).unwrap_or("something else");
        match of.iter_mut().find(|(held, _)| *held == what) {
            Some(held) => held.1 += r.line.count(),
            None => of.push((what, r.line.count())),
        }
    }
    let one = |(what, n): &(&str, usize)| {
        format!("{what}, {}", if *n == 1 { "once".to_string() } else { format!("{n} times") })
    };
    of.iter().map(one).collect::<Vec<_>>().join("; ")
}

/// A sentence of the page's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// Its part of the page: one of [`PARTS`], [`GOAL`], [`NEXT`] or [`UNREAD`].
    pub part: &'static str,
    /// It, in the app's words.
    pub words: String,
}

/// What comes next.
pub const NEXT: &str = "next";
/// What could not be read.
pub const UNREAD: &str = "unread";

/// The page in the app's words, in the order it is read. What stands under each is [`Page::of`] its part.
#[must_use]
pub fn said(page: &Page) -> Vec<Said> {
    if page.is_quiet() {
        let cost = spent(page).map(|words| format!(" {words}")).unwrap_or_default();
        let words = format!("Nothing was changed, and nothing waits for you.{cost}");
        return vec![Said { part: CHANGED, words }];
    }
    let mut out: Vec<Said> = Vec::new();
    let mut say = |part: &'static str, words: String| out.push(Said { part, words });
    for ((_, a), by) in page.aims.iter().zip(page.told.iter().chain(std::iter::repeat(&None))) {
        let by = by.as_ref().map(|name| format!(" So says {}.", one_line::quoted(name, 60))).unwrap_or_default();
        say(GOAL, format!("{}{by}", far(a)));
    }
    if page.hidden.iter().any(|h| h == GOAL) {
        say(GOAL, "How far its goals are is not known.".to_string());
    }
    let part = |part: &'static str, head: &str, none: Option<&str>| {
        let words = match page.count(part) {
            Count::Exactly(0) => return none.map(|words| Said { part, words: words.to_string() }),
            Count::Exactly(_) => format!("{head}: {}.", counted(page.of(part))),
            Count::AtLeast(_) => format!("{head}: {}, and there may be more.", counted(page.of(part))),
            Count::Unknown => format!("{head}: not known."),
        };
        Some(Said { part, words })
    };
    let answers = |what: &str| page.of(ANSWERED).filter(|r| r.line.what == what).count();
    let answered = match page.count(ANSWERED) {
        Count::Exactly(0) => None,
        Count::Unknown => Some("Your answers: not known.".to_string()),
        _ => Some(format!("You answered: {} yes, {} no.", answers("yes"), answers("no"))),
    };
    let short = |state: &str| page.of(FAILED).filter(|r| r.line.what == state).count();
    let failed = match page.count(FAILED) {
        Count::Exactly(0) => None,
        Count::Unknown => Some("Ended short: not known.".to_string()),
        _ => {
            let each = ["failed", "cancelled", "stopped"].map(|s| (s, short(s))).into_iter().filter(|(_, n)| *n > 0);
            let each: Vec<String> = each.map(|(s, n)| format!("{n} {s}")).collect();
            Some(format!("Ended short: {}.", each.join(", ")))
        }
    };
    let unseen = match page.count(UNSEEN) {
        Count::Exactly(0) => None,
        Count::Unknown => Some("What else was changed: not known.".to_string()),
        _ => Some(format!("Also changed, with no record of what it was: {}.", unseen_of(page))),
    };
    let after = |part: &'static str, words: Option<String>| words.map(|words| Said { part, words });
    out.extend(
        [
            part(CHANGED, "Changed", Some("Nothing was changed.")).map(|mut said| {
                said.words += &waiting_of(page);
                said
            }),
            part(UNDONE, "Taken back", None),
            after(UNSEEN, unseen),
            part(DROPPED, "Tried and dropped", None),
            part(WAITS, "Waits for you", Some("No question, proposal, draft, change or paused run waits for you.")),
            after(ANSWERED, answered),
            after(FAILED, failed),
            part(LEFT, "Left", None),
        ]
        .into_iter()
        .flatten(),
    );
    let next = page.aims.iter().filter(|(_, a)| !a.next.is_empty());
    let next = next.map(|(_, a)| format!("Next for {}: {}", quoted(&a.words), ends_with(&a.next)));
    out.extend(next.map(|words| Said { part: NEXT, words }));
    out.extend(after(SPENT, spent(page)));
    if !page.unread.is_empty() {
        let of = page.unread.iter().map(|(p, on)| {
            let file = p.file().map_or_else(|| "a record of a newer version".to_string(), |f| format!("ai/{f}"));
            format!("{} on {}", one_line::flat(&file, one_line::MAX), one_line::quoted(on, 60))
        });
        out.push(Said { part: UNREAD, words: format!("Could not be read: {}.", of.collect::<Vec<_>>().join(", ")) });
    }
    if page.newer > 0 {
        let words = format!("{} more, from a newer version of the app: update this one to read them.", page.newer);
        out.push(Said { part: UNREAD, words });
    }
    out
}

/// `words` in quotation marks. An apostrophe within a word stays: it closes no quotation of two marks.
fn quoted(words: &str) -> String {
    let letters: Vec<char> = words.chars().collect();
    let within = |at: usize| {
        at > 0 && letters[at - 1].is_alphanumeric() && letters.get(at + 1).is_some_and(|c| c.is_alphanumeric())
    };
    let kept = |(at, c): (usize, &char)| if "'\u{2019}".contains(*c) && within(at) { '\u{2bc}' } else { *c };
    let said = one_line::quoted(&letters.iter().enumerate().map(kept).collect::<String>(), one_line::MAX);
    said.replace('\u{2bc}', "\u{2019}")
}

/// The same at the end of a sentence: what ends in a stop of its own has no second one.
fn ends_with(words: &str) -> String {
    let said = quoted(words);
    let stopped = said.trim_end_matches('\u{201d}').ends_with(['.', '!', '?', '\u{2026}']);
    if stopped { said } else { format!("{said}.") }
}

/// How many of the things that changed wait for the person's yes as well, in words after what counts them: nothing of them is done yet.
fn waiting_of(page: &Page) -> String {
    let waits = |r: &&Row| {
        let from = &r.line.from;
        from.kind == CREW && page.asked.iter().any(|(on, of, n)| (on, of, *n) == (&r.on, &from.of, from.n))
    };
    let (all, asked) = (page.of(CHANGED).count(), page.of(CHANGED).filter(waits).count());
    match (asked, all) {
        (0, _) => String::new(),
        (1, 1) => " It waits for your yes.".to_string(),
        (n, all) if n == all => " They wait for your yes.".to_string(),
        (1, _) => " 1 of them waits for your yes.".to_string(),
        (n, _) => format!(" {n} of them wait for your yes."),
    }
}

/// A goal in the words of whoever set it, `by`, and whose it is.
#[must_use]
pub fn goal_called(by: &str, words: &str) -> String {
    let whose = match by {
        goal::PERSON => "Your goal",
        goal::CLAUDE => "Claude\u{2019}s goal for you",
        _ => "Goal",
    };
    format!("{whose}: {}", ends_with(words))
}

/// How far a goal is, in words.
fn far(a: &Aim) -> String {
    let words = goal_called(&a.by, &a.words);
    let (of, proven) = (a.of.max(0), a.proven.clamp(0, a.of.max(0)));
    let much = format!("{proven} of {of} proven");
    match a.state.as_str() {
        goal::DROPPED if a.ended.is_empty() => return format!("{words} Given up at {much}."),
        // Why it is over may say how far it was.
        goal::DROPPED if a.ended.contains(&format!("{proven} of {of}")) => {
            return format!("{words} Given up: {}", ends_with(&a.ended));
        }
        goal::DROPPED => return format!("{words} Given up at {much}: {}", ends_with(&a.ended)),
        goal::MET => {
            return format!("{words} Ai has done everything it set out to do for it. Is it reached?");
        }
        // Nobody else can, of a goal of theirs.
        goal::DONE if a.by == goal::PERSON && a.ended == goal::BY_HAND => {
            return format!("{words} You called it reached.");
        }
        goal::DONE => return format!("{words} Done: {much}."),
        goal::OPEN => {}
        _ => return format!("{words} How it stands is from a newer version of the app."),
    }
    if of == 0 {
        return format!("{words} Nobody has said yet how to tell that it is reached.");
    }
    let moved = match proven - a.before.clamp(0, of) {
        0 if a.tried > 0 => {
            format!(", as before, after {} tried for it", some(usize::try_from(a.tried).unwrap_or(0), "unit"))
        }
        0 => ", as before".to_string(),
        n if n > 0 => format!(", {n} more than before"),
        n => format!(", {} fewer than before", -n),
    };
    format!("{words} {much}{moved}.")
}

fn spent(page: &Page) -> Option<String> {
    let c = &page.cost;
    let calls = |n: i32| format!("{n} call{}", if n == 1 { "" } else { "s" });
    let cents = double_to_long((c.dollars * 100.0).round_ties_even());
    let dollars = match (c.dollars > 0.0, cents) {
        (false, _) => None,
        (true, 0) => Some("less than a cent".to_string()),
        (true, cents) => Some(format!("about ${}.{:02}", cents / 100, cents % 100)),
    };
    let plan = (c.plan > 0).then(|| format!("{} on a plan", calls(c.plan)));
    let unpriced = (c.unpriced > 0).then(|| format!("{} with no price on record", calls(c.unpriced)));
    let all: Vec<String> = [dollars, plan, unpriced].into_iter().flatten().collect();
    let hidden = page.hidden.iter().any(|h| h == SPENT);
    match (all.is_empty(), hidden) {
        (true, false) => None,
        (true, true) => Some("Spent: not known.".to_string()),
        (false, false) => Some(format!("Spent: {}.", all.join(", "))),
        (false, true) => Some(format!("Spent: at least {}.", all.join(", "))),
    }
}

/// How a run stands, in words.
fn stands(run: &Run) -> String {
    let how = match run.how.as_str() {
        WORKING => "still at work",
        OVER => "ended",
        BUDGET => "its budget ran out",
        PAUSED => "paused, until you press Go on",
        STOPPED if run.from.kind == SWARM => "stopped",
        STOPPED => "you stopped it",
        CUT_OFF => "the app closed under it",
        _ => "how it stands is not known",
    };
    if run.why.is_empty() { how.to_string() } else { format!("{how}: {}", one_line::flat(&run.why, one_line::MAX)) }
}
