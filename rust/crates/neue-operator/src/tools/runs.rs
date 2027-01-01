//! What ran, and what runs: Ai's crews, Heavy Swarm's campaigns and the courses studied, read off their own files.

use neue_core::ai::chat::Usage;
use neue_core::ai::crew::crew_clearing::{self, EndedCrew, Looks};
use neue_core::ai::crew::crew_fold::{self, CrewSnapshot, TaskState};
use neue_core::ai::crew::crew_log::{self, CrewEntry};
use neue_core::ai::crew::crew_review::{self, CrewWrite};
use neue_core::ai::crew::proven_alone;
use neue_core::ai::swarm::campaign;
use neue_core::ai::swarm::campaign_log;
use neue_core::ai::swarm::failover::for_review;
use neue_core::ai::swarm::keep::draft;
use neue_core::ai::tool_spec;
use neue_core::ai::web::{one_line, untrusted};
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::operator::{operator_digest, operator_files, runs_brief};
use neue_pages::library::fixed;

use super::{Tools, or_none, safe_id, said};
use crate::files::{Files, Found, size};
use crate::operate::crew::SWARM;
use crate::words::take;

/// A crew's run, read off its log.
pub(super) struct CrewRun {
    pub(super) conversation: String,
    pub(super) file: Found,
    pub(super) started: i64,
    pub(super) snapshot: CrewSnapshot,
    /// When its run was over, where its log says so.
    over_at: Option<i64>,
}

/// `stampOf(f)`.
fn stamp_of(f: &Found) -> i64 {
    let name = f.name();
    let name = name.strip_prefix("log-").unwrap_or(name);
    kotlin::to_long_or_null(name.strip_suffix(".jsonl").unwrap_or(name)).unwrap_or(f.changed)
}

#[allow(clippy::case_sensitive_file_extension_comparisons)] // As Kotlin reads the names.
fn is_log(name: &str) -> bool {
    name.starts_with("log") && name.ends_with(".jsonl")
}

/// `cost(s)`.
fn cost(s: &Usage) -> String {
    format!("{} tokens{}", s.input.wrapping_add(s.output), dollars(s))
}

fn dollars(s: &Usage) -> String {
    s.cost_usd.map(|usd| format!(" \u{b7} ${}", fixed(usd, 2))).unwrap_or_default()
}

/// A crew's run as its log's place says it: what is in the log is read only of those that are told.
pub(super) struct CrewLog {
    conversation: String,
    pub(super) file: Found,
    pub(super) started: i64,
    live: bool,
}

impl CrewLog {
    fn read(self, files: &Files) -> CrewRun {
        let entries = crew_log::read(&files.text(&self.file.rel).unwrap_or_default());
        let snapshot = crew_fold::fold(&entries, self.live);
        let over = |e: &&CrewEntry| e.kind == crew_log::BUDGET && e.state.as_deref() == Some(crew_log::OVER);
        let over_at = entries.iter().rev().find(over).map(|e| e.at);
        CrewRun { conversation: self.conversation, file: self.file, started: self.started, snapshot, over_at }
    }
}

impl CrewRun {
    /// When it was over, of one that is told by itself.
    fn told_over(&self) -> Option<i64> {
        self.over_at.filter(|_| !self.conversation.starts_with(SWARM))
    }
}

/// Whether the newest run of `conversation` is over, by its log.
pub(crate) fn crew_ended(files: &Files, conversation: &str) -> bool {
    let logs = files.inside(&format!("ai/{}/{conversation}", crew_log::FOLDER));
    let newest = logs.iter().filter(|f| !f.folder && is_log(f.name())).max_by_key(|f| stamp_of(f));
    let text = newest.and_then(|f| files.text(&f.rel)).unwrap_or_default();
    crew_fold::fold(&crew_log::read(&text), true).over
}

fn because(why: &str) -> String {
    if kotlin::is_blank(why) { String::new() } else { format!(": {}", take(why, 200)) }
}

/// What a crew wrote, by the numbers its keep and its undo take.
fn wrote(files: &Files, conversation: &str) -> Vec<CrewWrite> {
    crew_review::read(files.text(&format!("ai/{}", crew_review::path(conversation))).as_deref())
}

/// Whether nothing decides it but a hand: its task had read from outside the app. Any other write is kept by itself when its conversation goes on
/// ([`crew_review::settle`]), and "waits" said of it would send Claude to decide what nobody has to.
fn waits(w: &CrewWrite) -> bool {
    w.pending() && w.tainted()
}

/// How many of them are not decided, for a line.
fn waiting(writes: &[CrewWrite]) -> Option<String> {
    let counted = |n: usize, one: &str, many: &str| match n {
        0 => None,
        1 => Some(format!("1 write {one}")),
        n => Some(format!("{n} writes {many}")),
    };
    let held = writes.iter().filter(|w| waits(w)).count();
    let stand = writes.iter().filter(|w| w.pending()).count() - held;
    let held = counted(held, "waits for a keep or an undo", "wait for a keep or an undo");
    let stand = counted(stand, "stands and may be undone", "stand and may be undone");
    let all: Vec<String> = held.into_iter().chain(stand).collect();
    (!all.is_empty()).then(|| all.join(", "))
}

impl Tools {
    /// Every run there is a log of, or `conversation`'s, the newest first. A campaign leaves one a unit, thousands in a month, so
    /// none is read here.
    pub(super) fn crew_logs(&self, files: &Files, conversation: Option<&str>) -> Vec<CrewLog> {
        let live = self.desk.live_crews();
        let mut out = Vec::new();
        for folder in files.inside(&format!("ai/{}", crew_log::FOLDER)) {
            if !folder.folder || conversation.is_some_and(|c| c != folder.name()) {
                continue;
            }
            let mut logs = files.inside(&folder.rel);
            logs.retain(|f| !f.folder && is_log(f.name()));
            let newest = logs.iter().map(stamp_of).max();
            for file in logs {
                let started = stamp_of(&file);
                // Only the newest run of a crew the app runs now is live; an older one's unended task stopped with its launch.
                let live = Some(started) == newest && live.iter().any(|c| c == folder.name());
                out.push(CrewLog { conversation: folder.name().to_string(), file, started, live });
            }
        }
        out.sort_by_key(|r| std::cmp::Reverse(r.started));
        out
    }

    /// The runs `of` those logs.
    pub(super) fn crews(
        &self,
        files: &Files,
        conversation: Option<&str>,
        of: impl Fn(&CrewLog) -> bool,
    ) -> Vec<CrewRun> {
        self.crew_logs(files, conversation).into_iter().filter(of).map(|log| log.read(files)).collect()
    }

    /// The crews that were cleared, or `conversation`'s, by the line kept of each, the newest first: those whose log is gone. All of them
    /// began and ended thirty days ago or more ([`crew_clearing::AFTER_MS`]), so they are read only where the logs do not reach so
    /// far. This desk's alone, as the logs are: what another device tells of its crews is nobody's to read but the person's.
    fn cleared(files: &Files, conversation: Option<&str>) -> Vec<EndedCrew> {
        let looks = files.text(&format!("ai/{}", crew_clearing::LOOKS)).and_then(|text| Looks::read(&text));
        let Some(looks) = looks else { return Vec::new() };
        let mut found = files.inside(&format!("ai/{}", crew_clearing::FOLDER));
        found.retain(|f| !f.folder && crew_clearing::is_of(f.name(), &looks.whose));
        let texts: Vec<String> = found.iter().filter_map(|f| files.text(&f.rel)).collect();
        let mut all = crew_clearing::all(texts.iter().map(String::as_str));
        all.retain(|crew| {
            let log = format!("ai/{}/{}/{}.jsonl", crew_log::FOLDER, crew.conversation, crew.run);
            conversation.is_none_or(|of| of == crew.conversation) && files.resolve(&log).is_err()
        });
        all.sort_by_key(|crew| std::cmp::Reverse(crew.began));
        all
    }

    /// `lastEnds(n)`: the last crews and tasks to end anywhere, with their reasons: a crew whose root worked alone has no task, and its
    /// end is the one asked for (B1769). A campaign's units are told by the campaign. An end is in its log by the time the log was last
    /// written, so once `n` ends are later than that of the next one, no more are read.
    pub(super) fn last_ends(&self, files: &Files, n: usize) -> String {
        let mut logs: Vec<(usize, CrewLog)> = self.crew_logs(files, None).into_iter().enumerate().collect();
        logs.sort_by_key(|(_, log)| std::cmp::Reverse(log.file.changed));
        let mut crews: Vec<(usize, CrewRun)> = Vec::new();
        let mut latest: Vec<i64> = Vec::new();
        for (at, log) in logs {
            if n.checked_sub(1).and_then(|last| latest.get(last)).is_some_and(|end| *end > log.file.changed) {
                break;
            }
            let run = log.read(files);
            latest.extend(run.snapshot.tasks.iter().filter(|t| t.state.ended()).map(|t| t.ended_at.unwrap_or(0)));
            latest.extend(run.told_over());
            latest.sort_unstable_by_key(|end| std::cmp::Reverse(*end));
            latest.truncate(n);
            crews.push((at, run));
        }
        crews.sort_by_key(|(at, _)| *at);
        let old = self.desk.now().saturating_sub(crew_clearing::AFTER_MS);
        let short = latest.len() < n || latest.last().is_some_and(|end| *end <= old);
        let cleared = if short { Self::cleared(files, None) } else { Vec::new() };
        let cleared: Vec<(&str, CrewSnapshot)> =
            cleared.iter().map(|crew| (crew.conversation.as_str(), crew.snapshot())).collect();
        let tasks = crews.iter().map(|(_, r)| (r.conversation.as_str(), &r.snapshot));
        let tasks = tasks.chain(cleared.iter().map(|(of, snapshot)| (*of, snapshot))).flat_map(|(of, s)| {
            s.tasks.iter().filter(|t| t.state.ended()).map(move |t| {
                let words = format!("crew {of} \u{b7} {} ({}) {}{}", t.id, t.role, t.state.word(), because(&t.why));
                (t.ended_at.unwrap_or(0), words)
            })
        });
        let over = crews.iter().filter_map(|(_, r)| {
            let why = because(r.snapshot.over_why.as_deref().unwrap_or_default());
            r.told_over().map(|at| (at, format!("crew {} \u{b7} the run is over{why}", r.conversation)))
        });
        // A crew's end before the ends of its tasks, where they came together.
        let mut ends: Vec<(i64, String)> = over.chain(tasks).collect();
        ends.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
        let lines: Vec<String> =
            ends.iter().take(n).map(|(at, words)| format!("- {} \u{b7} {words}\n", self.when(*at))).collect();
        or_none(&lines.concat()).to_string()
    }

    pub(super) fn runs(&self, input: &Object) -> Result<String, String> {
        let files = self.files()?;
        let kind = said(input, "kind");
        let of = |k: &str| kind.is_none_or(|kind| kind == k);
        let brief = tool_spec::bool(input, "brief") == Some(true);
        let now = self.desk.now();
        if let Some(id) = said(input, "id") {
            if !safe_id(id) {
                return Err("An id is letters, digits, '.', '_' and '-' only".to_string());
            }
            let mut out = String::new();
            if of("crew") {
                let runs = self.crews(&files, Some(id), |_| true);
                match runs.first() {
                    Some(newest) if brief => {
                        out.push_str(&format!("{}\n", runs_brief::crew(id, &newest.snapshot, now)));
                        if let Some(waits) = waiting(&wrote(&files, id)) {
                            out.push_str(&format!("{waits}: desk_runs {id} without brief lists them.\n"));
                        }
                    }
                    _ => runs.iter().for_each(|r| out.push_str(&format!("{}\n", self.crew_in_full(&files, r)))),
                }
                if !brief {
                    out.push_str(&Self::writes_in_full(&wrote(&files, id)));
                }
                if !brief || runs.is_empty() {
                    for crew in Self::cleared(&files, Some(id)) {
                        let line = self.run_line(&crew.conversation, crew.began, &crew.snapshot());
                        let what = one_line::quoted(&crew.what, one_line::MAX);
                        out.push_str(&format!("Cleared 30 days after it ended, one line kept (for {what}):\n{line}\n"));
                    }
                }
            }
            if of("campaign")
                && let Some(said) = self.campaign(&files, id)
            {
                out.push_str(&format!("{said}\n"));
            }
            if of("study")
                && let Some(said) = self.study(&files, id)
            {
                out.push_str(&format!("{said}\n"));
            }
            if kotlin::is_blank(&out) {
                return Ok(format!("Nothing with the id {id}: desk_runs with no id lists them."));
            }
            return Ok(out);
        }
        if brief && of("crew") {
            // The crews that are working, a block each; then the last five ends.
            let at_work = |r: &CrewRun| r.snapshot.tasks.iter().any(|t| !t.state.ended());
            let live = self.crews(&files, None, |log| log.live).into_iter().filter(at_work);
            let blocks: Vec<String> = live.map(|r| runs_brief::crew(&r.conversation, &r.snapshot, now)).collect();
            let working = if blocks.is_empty() { "No crew is working.".to_string() } else { blocks.join("\n") };
            return Ok(format!("{working}\nEnds lately:\n{}", self.last_ends(&files, 5)));
        }
        let mut out = String::new();
        if of("crew") {
            let logs: Vec<CrewLog> = self.crew_logs(&files, None).into_iter().take(20).collect();
            let old = now.saturating_sub(crew_clearing::AFTER_MS);
            let short = logs.len() < 20 || logs.last().is_some_and(|log| log.started <= old);
            let cleared = if short { Self::cleared(&files, None) } else { Vec::new() };
            let mut lines: Vec<(i64, String)> =
                logs.into_iter().map(|log| (log.started, self.crew_line(&files, &log.read(&files)))).collect();
            let kept = cleared.iter().take(20);
            lines.extend(kept.map(|c| (c.began, self.run_line(&c.conversation, c.began, &c.snapshot()))));
            lines.sort_by_key(|(began, _)| std::cmp::Reverse(*began));
            let lines: String = lines.into_iter().take(20).map(|(_, line)| line).collect();
            out.push_str(&format!("Crews (ai/crews/), newest first:\n{}", or_none(&lines)));
        }
        if of("campaign") {
            out.push_str(&format!("\nHeavy Swarm campaigns (ai/swarm/):\n{}", or_none(&self.campaigns(&files))));
        }
        if of("study") {
            out.push_str(&format!("\nCourse studies (ai/courses/):\n{}", or_none(&self.studies(&files))));
        }
        out.push_str(&format!("\nEnds lately:\n{}", self.last_ends(&files, 10)));
        Ok(out)
    }

    fn crew_line(&self, files: &Files, r: &CrewRun) -> String {
        let mut line = self.run_line(&r.conversation, r.started, &r.snapshot);
        line.truncate(line.trim_end_matches('\n').len());
        // Said of one whose log is there: of one that was cleared there is no other kind.
        if r.snapshot.over {
            line.push_str(&format!(" \u{b7} over{}", because(r.snapshot.over_why.as_deref().unwrap_or_default())));
        }
        if let Some(waits) = waiting(&wrote(files, &r.conversation)) {
            line.push_str(&format!(" \u{b7} {waits}"));
        }
        line + "\n"
    }

    /// Each write with what its keep and its undo are asked by.
    fn writes_in_full(all: &[CrewWrite]) -> String {
        if all.is_empty() {
            return String::new();
        }
        let line = |w: &CrewWrite| {
            let state = match w.state.as_str() {
                _ if waits(w) => "waits for a keep".to_string(),
                // It stands where it was put, and is kept by itself once the conversation goes on.
                _ if w.pending() => "stands, and may be undone".to_string(),
                _ if proven_alone::proved(w) => "kept by the app itself, and may be undone".to_string(),
                decided if w.by_claude() && w.claudes_reason().is_empty() => format!("{decided} by Claude"),
                decided if w.by_claude() => {
                    format!("{decided} by Claude, because {}", w.claudes_reason())
                }
                decided => decided.to_string(),
            };
            let outside = if w.tainted() { " \u{b7} its task had read from outside the app" } else { "" };
            format!("- n {} \u{b7} {state} \u{b7} {} said {}{outside}\n", w.n, w.tool, one_line::quoted(&w.words, 200))
        };
        let lines: String = all.iter().map(line).collect();
        format!("What it wrote (desk_crew keep and undo take the conversation and the n):\n{lines}\n")
    }

    fn run_line(&self, conversation: &str, started: i64, s: &CrewSnapshot) -> String {
        let mut by: Vec<(&str, usize)> = Vec::new();
        for t in &s.tasks {
            match by.iter_mut().find(|(word, _)| *word == t.state.word()) {
                Some((_, n)) => *n += 1,
                None => by.push((t.state.word(), 1)),
            }
        }
        let by = by.iter().map(|(word, n)| format!("{n} {word}")).collect::<Vec<_>>().join(", ");
        // "0 tasks ()" reads as a run that did nothing.
        let by =
            if s.tasks.is_empty() { "its root alone".to_string() } else { format!("{} tasks ({by})", s.tasks.len()) };
        let ends = s.tasks.iter().filter(|t| t.state != TaskState::Done && !kotlin::is_blank(&t.why));
        // The first of several that ended together, as Kotlin's `maxByOrNull` keeps it.
        let last = ends.rev().max_by_key(|t| t.ended_at.unwrap_or(0));
        let mut out =
            format!("- {} \u{b7} began {} \u{b7} {by} \u{b7} {}", conversation, self.when(started), cost(&s.spent));
        if let Some(limit) = &s.limit {
            out.push_str(&format!(" \u{b7} {limit}"));
        }
        if let Some(last) = last {
            out.push_str(&format!(" \u{b7} last end: {}: {}", last.id, take(&last.why, 160)));
        }
        out.push('\n');
        out
    }

    /// The folders of `at` that hold `file`, the last changed first.
    pub(super) fn holding(files: &Files, at: &str, file: &str) -> Vec<(Found, Found)> {
        let folders = files.inside(at).into_iter().filter(|f| f.folder);
        let held = |d: Found| {
            let own = files.resolve(&format!("{}/{file}", d.rel)).ok().filter(|f| !f.folder)?;
            Some((d, own))
        };
        folders.filter_map(held).collect()
    }

    /// `forReview(d)`: what the campaign in folder `at` tells the person while too many of its drafts wait for them; empty while
    /// they do not.
    fn for_review(files: &Files, at: &str) -> String {
        let drafts = files.inside(&format!("{at}/drafts"));
        let drafts: Vec<_> = drafts.iter().filter_map(|f| draft::read(files.text(&f.rel).as_deref())).collect();
        let held = for_review::held(&drafts);
        if !for_review::full(held) {
            return String::new();
        }
        for_review::words(Self::state_of(files, at), held)
    }

    /// `stateOf(d)`: whether the campaign in folder `at` runs, is paused or was stopped: its log says (B1399); its file says only
    /// how it was made.
    pub(super) fn state_of(files: &Files, at: &str) -> &'static str {
        let log = campaign_log::read(files.text(&format!("{at}/log.jsonl")).as_deref());
        campaign_log::fold(&log, &|_| String::new()).state
    }

    /// `toldOf(d)`: the same, as a campaign's line ends with it.
    fn told_of(files: &Files, at: &str) -> String {
        let words = Self::for_review(files, at);
        if words.is_empty() { words } else { format!(" \u{b7} tells the owner \u{201c}{words}\u{201d}") }
    }

    /// The campaigns that wait for the person's review, as the digest names them, the last touched first.
    pub(super) fn reviews(files: &Files) -> Vec<String> {
        let mut all = Self::holding(files, "ai/swarm", "campaign.json");
        all.sort_by_key(|(d, _)| std::cmp::Reverse(d.changed));
        let one = |(d, f): &(Found, Found)| {
            let words = Self::for_review(files, &d.rel);
            let name = campaign::read(files.text(&f.rel).as_deref()).map(|c| c.name).unwrap_or_default();
            (!words.is_empty()).then(|| operator_digest::waits(d.name(), &name, &words))
        };
        all.iter().filter_map(one).collect()
    }

    pub(super) fn campaigns(&self, files: &Files) -> String {
        let mut all = Self::holding(files, "ai/swarm", "campaign.json");
        all.sort_by_key(|(d, _)| std::cmp::Reverse(d.changed));
        let line = |(d, f): &(Found, Found)| {
            let c = campaign::read(files.text(&f.rel).as_deref());
            let named = c.as_ref().map(|c| c.name.as_str()).filter(|n| !kotlin::is_blank(n)).unwrap_or("(unnamed)");
            let deck = c.as_ref().map_or("?", |c| c.deck.as_str());
            let state = if c.is_some() { Self::state_of(files, &d.rel) } else { "unreadable" };
            let (touched, told) = (self.when(d.changed), Self::told_of(files, &d.rel));
            format!("- {} \u{b7} {named} \u{b7} deck {deck} \u{b7} {state} \u{b7} touched {touched}{told}\n", d.name())
        };
        all.iter().take(20).map(line).collect()
    }

    pub(super) fn studies(&self, files: &Files) -> String {
        let mut all = Self::holding(files, "ai/courses", "course.json");
        all.sort_by_key(|(_, f)| std::cmp::Reverse(f.changed));
        let line = |(d, f): &(Found, Found)| format!("- {} \u{b7} {}\n", d.name(), self.study_line(files, f));
        all.iter().take(20).map(line).collect()
    }

    pub(super) fn crew_in_full(&self, files: &Files, r: &CrewRun) -> String {
        let s = &r.snapshot;
        let named = |name: &str| if kotlin::is_blank(name) { "(unnamed)".to_string() } else { name.to_string() };
        let mut out = format!("Crew {}, the run begun {} ({})\n", r.conversation, self.when(r.started), r.file.rel);
        if let Some(p) = &s.profile {
            out.push_str(&format!("Profile: {}\n", named(&p.name)));
        }
        let unpriced = if s.unpriced { " (some calls unpriced)" } else { "" };
        let over = s.overrun.input.wrapping_add(s.overrun.output);
        let over = if over > 0 { format!(" \u{b7} after its budget's stop: {over} tokens") } else { String::new() };
        out.push_str(&format!("Spent: {}{unpriced}{over}\n", cost(&s.spent)));
        if let Some(limit) = &s.limit {
            out.push_str(&format!("Budget: {limit}\n"));
        }
        if let Some(asking) = &s.asking {
            out.push_str(&format!("Its budget asks: {asking}\n"));
        }
        if s.over {
            out.push_str(&match s.over_why.as_deref().filter(|why| !kotlin::is_blank(why)) {
                Some(why) => format!("The run is over{}\n", because(why)),
                None => "The run is over.\n".to_string(),
            });
        }
        for t in &s.tasks {
            let lane = if kotlin::is_blank(&t.lane) { "?" } else { &t.lane };
            let model = if kotlin::is_blank(&t.model) { String::new() } else { format!(" \u{b7} model {}", t.model) };
            let ended = t.ended_at.map(|at| format!(" \u{b7} ended {}", self.when(at))).unwrap_or_default();
            out.push_str(&format!(
                "\n- {} \u{b7} {} \u{b7} {} \u{b7} lane {lane}{model} \u{b7} {} steps\n  parent {} \u{b7} spawned \
                 {}{ended} \u{b7} {}\n  brief: {}\n",
                t.id,
                t.role,
                t.state.word(),
                t.steps,
                t.parent,
                self.when(t.spawned_at),
                cost(&t.spent),
                take(&t.brief, 300)
            ));
            let mut say = |label: &str, words: &str| {
                if !kotlin::is_blank(words) {
                    out.push_str(&format!("  {label}: {words}\n"));
                }
            };
            say("END", &t.why);
            say("last progress", &take(&t.progress, 200));
            say("part", &t.part);
            say("waiting on the person", t.waiting_on.as_deref().unwrap_or_default());
            say("waiting for", t.waiting_for.as_deref().unwrap_or_default());
            if !t.resumable {
                out.push_str("  its transcript passed its cap: not resumable\n");
            }
            if !kotlin::is_blank(&t.report) {
                out.push_str(&format!("  report: {}\n", take(&t.report, 600)));
            }
            let at = format!("ai/crews/{}/{}/session.json", r.conversation, t.id);
            if let Ok(f) = files.resolve(&at) {
                out.push_str(&format!("  transcript: {} ({})\n", f.rel, size(f.size)));
            }
        }
        out
    }

    pub(super) fn campaign(&self, files: &Files, id: &str) -> Option<String> {
        let at = format!("ai/swarm/{id}");
        let c = campaign::read(Some(&files.text(&format!("{at}/campaign.json"))?));
        let or = |words: Option<&String>, none: &str| words.cloned().unwrap_or_else(|| none.to_string());
        let mut out = format!(
            "Campaign {id} ({at}/): {} \u{b7} deck {} \u{b7} {} \u{b7} made {} \u{b7} desk {}{}\n",
            or(c.as_ref().map(|c| &c.name), "(unreadable)"),
            or(c.as_ref().map(|c| &c.deck), "?"),
            if c.is_some() { Self::state_of(files, &at) } else { "?" },
            self.when(c.as_ref().map_or(0, |c| c.made)),
            or(c.as_ref().map(|c| &c.desk), "?"),
            Self::told_of(files, &at)
        );
        for (name, n) in [("log.jsonl", 40), ("journal.jsonl", 40), ("gates.jsonl", 20)] {
            let Some(found) = files.resolve(&format!("{at}/{name}")).ok().filter(|f| !f.folder) else { continue };
            let text = Self::text_of(files, &found, Some(n), None).unwrap_or_else(|why| why);
            out.push_str(&format!("\n{name}, the last {n} lines:\n{}\n", untrusted::wrap(&found.rel, &text)));
        }
        if files.resolve(&format!("{at}/drafts")).is_ok_and(|f| f.folder) {
            out.push_str(&format!("\nDrafts waiting: {}\n", files.inside(&format!("{at}/drafts")).len()));
        }
        Some(out)
    }

    pub(super) fn study(&self, files: &Files, id: &str) -> Option<String> {
        let found = files.resolve(&format!("ai/courses/{id}/course.json")).ok().filter(|f| !f.folder)?;
        let text = Self::text_of(files, &found, None, None).unwrap_or_else(|why| why);
        Some(format!(
            "Course study {id} ({}): {}\n\n{}",
            found.rel,
            self.study_line(files, &found),
            untrusted::wrap(&found.rel, &take(&text, operator_files::PAGE * 4))
        ))
    }

    /// `studyLine(f)`: a study's state off its file's plain fields, whatever build wrote it.
    pub(super) fn study_line(&self, files: &Files, f: &Found) -> String {
        let Some(Ok(Element::Object(o))) = files.text(&f.rel).map(|t| json::parse_strict(&t)) else {
            return "unreadable".to_string();
        };
        let plain = |(key, value): (&str, &Element)| {
            let said = match value {
                Element::Primitive { content, .. } => content.clone(),
                Element::Null => "null".to_string(),
                _ => return None,
            };
            (kotlin::length(&said) < 120).then(|| format!("{key} {said}"))
        };
        let words: Vec<String> = o.entries().filter_map(plain).take(12).collect();
        format!("{} \u{b7} touched {}", words.join(" \u{b7} "), self.when(f.changed))
    }
}
