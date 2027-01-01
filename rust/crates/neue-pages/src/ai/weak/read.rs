//! What the app has recorded, read for the list of what is weak (improvement 133): away from the window, and nothing written.
//!
//! A file that is there and does not read is named and not taken for one with nothing in it: whole, where it is one record, and for its
//! other lines where it is one of lines. Only a last line still being written is let pass.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, SystemTime};

use neue_core::ai::better::weak::{About, Checked, DAYS, Records, Tally};
use neue_core::ai::check::fact_check::{Check, Verdict};
use neue_core::ai::crew::{crew_fold, crew_log, crew_review};
use neue_core::ai::evidence::ledger;
use neue_core::ai::feedback;
use neue_core::ai::goal::record;
use neue_core::ai::lint::rule;
use neue_core::ai::proposals::proposals;
use neue_core::ai::question_tools;
use neue_core::ai::questions::tray::{self, Question, State};
use neue_core::ai::swarm::keep::keep_journal;
use neue_core::ai::swarm::swarm_paths;
use neue_core::ai::trace::run_trace;
use neue_core::duel::provenance::Provenance;
use neue_core::duel::record::duel_results::{self, DuelResult};
use neue_core::kotlin;
use neue_core::prep::ledger_record::Record;
use neue_core::prep::matchup_ledger;
use neue_core::prep::prep_model::{FIRST, LOSS, SECOND, SOURCE_AI, WIN};
use neue_core::stored::generated::TestGame;
use neue_profile::DataRoot;

use super::super::directory;
use super::super::memory::place;
use crate::work::Asked;

const DAY_MS: i64 = 24 * 3_600_000;
/// Where conversations are.
const SESSIONS: &str = "sessions";
/// Where a deck's proven numbers are.
const EVIDENCE: &str = "evidence";
/// Where the finished duels are.
const DUELS: &str = "duel/records";

/// What only the window has: the games Prep keeps, the library's decks by their prints, and the crews at work.
pub(super) struct Window {
    pub games: Vec<TestGame>,
    pub decks: HashMap<String, Vec<String>>,
    pub at_work: HashSet<String>,
}

/// The files as they are read, with what could not be.
struct Reader<'a> {
    root: &'a DataRoot,
    asked: &'a Asked,
    /// Before this nothing that is counted was written.
    since: SystemTime,
    unread: Vec<String>,
}

impl Reader<'_> {
    /// The files below `folder`, each where it stands under the data folder.
    fn files(&mut self, folder: &str) -> Vec<String> {
        self.root.files(folder).unwrap_or_else(|_| {
            self.unread.push(folder.to_string());
            Vec::new()
        })
    }

    /// What `file` says; none where it is gone, cannot be read, or nobody waits for it any more.
    fn text(&mut self, file: &str) -> Option<String> {
        if self.asked.stopped() || self.root.is_none(file) {
            return None;
        }
        let text = self.root.read(file).ok().and_then(|bytes| String::from_utf8(bytes).ok());
        if text.is_none() {
            self.unread.push(file.to_string());
        }
        text
    }

    /// Whether `file` was written since what is counted began. One that does not say when is read.
    fn lately(&self, file: &str) -> bool {
        self.root.stamp(file).map_or(true, |(_, written)| written >= self.since)
    }

    /// The one record that `file` is, or the file named.
    fn whole<T>(&mut self, file: &str, read: impl Fn(&str) -> Option<T>) -> Option<T> {
        let text = self.text(file)?;
        let read = read(&text);
        if read.is_none() {
            self.unread.push(file.to_string());
        }
        read
    }

    /// The lines of `file`, and the file named where a whole one of them does not read.
    fn lines<T>(&mut self, file: &str, read: impl Fn(&str) -> Vec<T>) -> Vec<T> {
        let Some(text) = self.text(file) else { return Vec::new() };
        let whole = text.rfind('\n').map_or("", |end| &text[..end]);
        if kotlin::lines(whole).into_iter().any(|line| !kotlin::is_blank(line) && read(line).is_empty()) {
            self.unread.push(file.to_string());
        }
        read(&text)
    }
}

/// `all`, each with the file it is from.
fn from<T>(file: &str, all: impl IntoIterator<Item = T>) -> impl Iterator<Item = (String, T)> {
    all.into_iter().map(move |one| (file.to_string(), one))
}

/// What is recorded, for `now`. It ends early where it is not waited for any more, and is then nobody's.
pub(super) fn records(root: &DataRoot, window: Window, now: i64, asked: &Asked) -> Records {
    // A day more than is counted, whatever hour it is.
    let days = u64::try_from(DAYS + 1).unwrap_or_default();
    let ago = Duration::from_hours(24 * days);
    let since = SystemTime::UNIX_EPOCH
        .checked_add(Duration::from_millis(u64::try_from(now).unwrap_or_default()))
        .and_then(|now| now.checked_sub(ago))
        .unwrap_or(SystemTime::UNIX_EPOCH);
    let mut reader = Reader { root, asked, since, unread: Vec::new() };
    let mut out = Records::default();
    runs(&mut reader, &mut out);
    crews(&mut reader, &mut out, &window.at_work);
    said(&mut reader, &mut out);
    games(&mut reader, &mut out, &window);
    let within = |at: i64| (now.saturating_sub(DAYS * DAY_MS)..=now).contains(&at);
    asked_and_ruled(&mut reader, &mut out, within);
    out.decks = window.decks;
    out.unread = reader.unread;
    out
}

/// Ai's runs, by the day.
fn runs(reader: &mut Reader<'_>, out: &mut Records) {
    for file in reader.files(&place(run_trace::FOLDER)) {
        if file.strip_suffix(".jsonl").is_some() && reader.lately(&file) {
            let read = reader.lines(&file, run_trace::read);
            out.runs.extend(from(&file, read));
        }
    }
}

/// The crews' tasks and writes, and Heavy Swarm's journals.
fn crews(reader: &mut Reader<'_>, out: &mut Records, at_work: &HashSet<String>) {
    let folder = place(crew_log::FOLDER);
    for file in reader.files(&folder) {
        let Some((crew, name)) = file.strip_prefix(&folder).and_then(|rest| rest.strip_prefix('/')?.split_once('/'))
        else {
            continue;
        };
        if !reader.lately(&file) {
            continue;
        }
        if file == place(&crew_review::path(crew)) {
            let read = reader.whole(&file, |text| crew_review::readable(Some(text)));
            out.writes.extend(from(&file, read.into_iter().flatten()));
        } else if name.strip_prefix("log-").is_some_and(|rest| rest.strip_suffix(".jsonl").is_some()) {
            // What was at work when the app ended came to nothing; what is at work now has not ended.
            let entries = reader.lines(&file, crew_log::read);
            out.tasks.extend(from(&file, crew_fold::fold(&entries, at_work.contains(crew)).tasks));
        }
    }
    let folder = place(swarm_paths::ROOT);
    for campaign in reader.root.list(&folder).unwrap_or_default() {
        let file = place(&swarm_paths::journal(&campaign));
        let read = reader.lines(&file, |text| keep_journal::read(Some(text)));
        if !read.is_empty() {
            out.journals.push((file, read));
        }
    }
}

/// What was said of Ai's work: the proposals, the person's marks, the checks of its answers, and what stands proven.
fn said(reader: &mut Reader<'_>, out: &mut Records) {
    for file in reader.files(&place(proposals::FOLDER)) {
        if file.strip_suffix(".json").is_some() {
            let read = reader.whole(&file, proposals::read_book);
            out.proposals.extend(from(&file, read.into_iter().flat_map(|book| book.proposals)));
        }
    }
    for file in reader.files(&place(EVIDENCE)) {
        if file.strip_suffix(".json").is_some() {
            let read = reader.whole(&file, |text| ledger::read_or_none(Some(text)));
            out.proven.extend(from(&file, read.into_iter().flatten()));
        }
    }
    let file = place(feedback::FILE);
    // A mark of a kind that this app has not is a newer one's and no broken line: it is passed by.
    if let Some(text) = reader.text(&file) {
        out.taps.extend(from(&file, feedback::read(Some(&text))));
    }
    for file in reader.files(&place(SESSIONS)) {
        if file.strip_suffix(".json").is_some() && reader.lately(&file) {
            let read = reader.whole(&file, directory::read);
            let Some(session) = read else { continue };
            for check in &session.checks {
                let at = usize::try_from(check.turn).ok().and_then(|turn| session.turns.get(turn)).map(|turn| turn.at);
                out.checked.extend(at.map(|at| (file.clone(), counted(check, at))));
            }
        }
    }
}

/// The decks' questions, goals and rules, by number alone: each of them is counted by when it came to be, as every other record is.
fn asked_and_ruled(reader: &mut Reader<'_>, out: &mut Records, within: impl Fn(i64) -> bool) {
    let mut each = |folder: &str, count: &mut dyn FnMut(&mut Reader<'_>, &str)| {
        for file in reader.files(&place(folder)) {
            if file.strip_suffix(".json").is_some() {
                count(reader, &file);
            }
        }
    };
    let tally = |about, lost, of, file: &str| Tally { about, lost, of, files: vec![file.to_string()] };
    each(tray::FOLDER, &mut |reader, file| {
        let Some(tray) = reader.whole(file, tray::read) else { return };
        let answered: Vec<State> =
            tray.all().filter(|q| q.answer().is_some_and(|a| within(a.at))).map(Question::state).collect();
        let no = answered.iter().filter(|state| **state == State::No).count();
        out.questions.push(tally(About::Tool(question_tools::HOLD.into()), no, answered.len(), file));
    });
    each(record::FOLDER, &mut |reader, file| {
        let Some(book) = reader.whole(file, record::read) else { return };
        let pieces: Vec<_> = book.goals.values().flat_map(|g| g.tried.values()).filter(|p| within(p.at)).collect();
        let nothing = pieces.iter().filter(|p| p.found.is_empty()).count();
        out.goals.push(tally(About::All, nothing, pieces.len(), file));
    });
    each(rule::FOLDER, &mut |reader, file| {
        let Some(rules) = reader.whole(file, |text| rule::read(Some(text))) else { return };
        for form in rule::FORMS {
            for (_, r) in rules.rules.iter().filter(|(_, r)| r.says.form == form) {
                let hits = r.refused.0.iter().filter(|(_, hit)| within(hit.when)).map(|(_, hit)| hit.times);
                let hits = hits.map(|n| usize::try_from(n).unwrap_or(0)).sum::<usize>();
                // The first is what the rule is for.
                out.rules.push(tally(About::Rule(form.into()), hits.saturating_sub(1), hits, file));
            }
        }
    });
}

/// A check by number alone. What nothing settled is neither right nor wrong.
fn counted(check: &Check, at: i64) -> Checked {
    let settled = |of: Verdict| check.claims.iter().filter(|c| c.checked && !c.opinion() && c.verdict == of).count();
    let wrong = settled(Verdict::Wrong);
    Checked { at, wrong, of: wrong + settled(Verdict::Ok) }
}

/// Prep's games and those of the finished duels, a game once.
fn games(reader: &mut Reader<'_>, out: &mut Records, window: &Window) {
    let mut records = Vec::new();
    let mut files = HashMap::new();
    for file in reader.files(DUELS) {
        if file.strip_suffix(".json").is_some()
            && let Some(read) = reader.whole(&file, duel_results::decode)
        {
            out.games.extend(at_the_table(&read).map(|game| (file.clone(), game)));
            files.insert(format!("record:{}:", read.id), file);
            records.push(Record::from(&read));
        }
    }
    let mut decks: Vec<&String> = window.decks.keys().collect();
    decks.sort_unstable();
    // A duel against Ai at this table is on Prep too: its record says more, and it is one game (B1804).
    let recorded = |g: &TestGame| {
        let of = g.id.strip_prefix("g-").filter(|_| g.source.as_deref() == Some(SOURCE_AI));
        of.is_some_and(|id| records.iter().any(|r| r.id == id))
    };
    let logged: Vec<TestGame> = window.games.iter().filter(|g| !recorded(g)).cloned().collect();
    for deck in decks {
        for game in matchup_ledger::gather(&logged, &records, deck, &[]) {
            let whose = game.id.rsplit_once(':').map(|(whose, _)| format!("{whose}:"));
            let file = whose.and_then(|whose| files.get(&whose)).cloned();
            out.games.push((file.unwrap_or_else(|| neue_store::FILE.to_string()), game));
        }
    }
}

/// A duel at this device's own table between the person and Ai, each at their own seat, as the person's game. The app's own search at
/// Ai's seat is not Ai, and one played on from a replay is no game of its own.
fn at_the_table(r: &DuelResult) -> Option<TestGame> {
    let ai = r.ai.as_ref().filter(|ai| ai.engine.is_none() && ai.clean())?;
    let (winner, person) = (r.winner?, 1 - ai.seat);
    if r.kind.is_some()
        || r.what_if
        || r.net
        || r.player(ai.seat) != Provenance::AI
        || r.player(person) != Provenance::PERSON
    {
        return None;
    }
    Some(TestGame {
        id: format!("table:{}", r.id),
        at: r.ended,
        deck_id: None,
        // Whoever it is against is not named: Ai's seat is one thing, whatever it plays.
        opponent: String::new(),
        opponent_name: String::new(),
        turn: (if r.first == person { FIRST } else { SECOND }).to_string(),
        game: 1,
        result: (if winner == person { WIN } else { LOSS }).to_string(),
        reason: None,
        key_cards: Vec::new(),
        minutes: None,
        note: String::new(),
        event_id: None,
        round: None,
        deck_print: None,
        source: Some(SOURCE_AI.to_string()),
        opponent_cards: None,
        opening: None,
        by: None,
    })
}
