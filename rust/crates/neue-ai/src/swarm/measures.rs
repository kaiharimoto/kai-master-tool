//! Heavy Swarm's measurement on the desk (`SwarmMeasures.kt`): the gate ledger, a question declared before its series plays and
//! its verdict read from that series' own record. The weekly sealed exam is switched off in this release, in Kotlin as here: it
//! is never sat and holds no writer; what of it is tested is `neue-core`'s.

use neue_core::ai::playbook::playbook::{Kind, Play, line_print};
use neue_core::ai::swarm::campaign::Campaign;
use neue_core::ai::swarm::campaign_log::{CampaignEntry, kinds};
use neue_core::ai::swarm::keep::keep_journal::JournalOutcome;
use neue_core::ai::swarm::measure::gate_ledger::{self, DECLARED, Found, GateEntry, Question, VERDICT};
use neue_core::ai::swarm::swarm_paths;
use neue_core::kotlin;
use neue_core::sync::sha256;

use super::{Swarms, held};
use crate::crews::take;
use crate::remote::kept;

/// `NEW_LINES`: how many kept lines are new before the question is asked again.
pub const NEW_LINES: usize = 5;
/// `QUESTION`.
pub const QUESTION: &str = "Does the kept playbook, read as the search's move order, make the search seat play better?";

/// What a declared series came to.
#[derive(Debug, Clone, PartialEq)]
pub struct Verdict {
    /// Whether it passed.
    pub pass: bool,
    /// Its p-value.
    pub p: Option<f64>,
    /// In words.
    pub words: String,
    /// The deck's print it was played on.
    pub print: String,
}

/// Told what a series came to; none when it did not end.
pub type Told = Box<dyn FnOnce(Option<Verdict>) + Send>;

/// `h.playbookSeries`: the search seat with the kept playbook as its order against without, on deals fixed before it plays.
pub trait Series: Send + Sync {
    /// `planFor(deck)`: the seeds of the swarm's own plan for its own deck, never the person's prepared one; none when it cannot
    /// be planned.
    fn plan(&self, deck: &str) -> Option<Vec<i64>>;
    /// `printNow(deck)`.
    fn print(&self, deck: &str) -> Option<String>;
    /// `running`.
    fn running(&self) -> bool;
    /// `startDeclared(deck, plan, told)`: exactly those deals played: why it did not begin, or none.
    fn start(&self, deck: &str, seeds: &[i64], told: Told) -> Option<String>;
    /// `stopDeclared()`.
    fn stop_declared(&self);
}

impl Swarms {
    /// `gates(c)`: its deck's gate ledger: the deck's own file, read with every campaign's older one of the same deck, so that a
    /// decided question is never asked again by a new campaign.
    ///
    /// # Errors
    ///
    /// One is there and does not read: a question it decided would be asked again.
    pub fn gates_of(&self, deck: &str) -> Result<Vec<GateEntry>, String> {
        let read = |path: &str| Ok::<_, String>(gate_ledger::read(kept(&*self.0.files, path)?.as_deref()));
        let mut out = read(&swarm_paths::deck_gates(deck))?;
        for c in self.all_campaigns().iter().filter(|c| c.deck == deck) {
            out.extend(read(&swarm_paths::gates(&c.id))?);
        }
        Ok(out)
    }

    fn add_gate(&self, c: &Campaign, e: &GateEntry) -> Result<(), String> {
        let line = gate_ledger::line(e).map_err(|why| why.what)?;
        self.0.files.append_line(&swarm_paths::deck_gates(&c.deck), &line)
    }

    /// `bookPrint(deck)`: the playbook's print for a gate: its checked lines, each by its own.
    fn book_print(&self, deck: &str) -> Option<String> {
        let book = self.stored(deck)?;
        let mut lines: Vec<String> =
            book.entries.iter().filter(|p| p.kind == Kind::Line && Play::checked(p)).map(line_print).collect();
        lines.sort_by(|a, b| kotlin::compare(a, b));
        Some(take(&sha256::hex_text(&lines.join("\n")), 24))
    }

    /// `gate(c)`: declared by code when [`NEW_LINES`] kept lines are new since the last one, its seeds, how many deals, the
    /// deck's print and the playbook's fixed in the declaration, and its series played on exactly those deals. Never run again
    /// with more.
    ///
    /// # Errors
    ///
    /// The ledger does not read, or the declaration is not in it: nothing was played.
    pub(super) fn gate(&self, c: &Campaign) -> Result<(), String> {
        let Some(series) = self.0.home.series() else { return Ok(()) };
        let (now, all) = (self.now(), self.gates_of(&c.deck)?);
        let decided = |key: &str| all.iter().any(|v| v.kind == VERDICT && v.key == key);
        // A declaration still waiting and not playing in this run of the app: its own deals again, never more.
        for d in all.iter().filter(|d| d.kind == DECLARED && !decided(&d.key)) {
            if held(&self.0.campaigns.gates).contains(&d.key) || series.running() {
                continue;
            }
            let Some(seeds) = series.plan(&c.deck) else { continue };
            let same = series.print(&c.deck).as_ref() == Some(&d.print);
            if same && self.book_print(&c.deck).as_ref() == Some(&d.book) {
                self.play(c, d, &seeds);
            }
        }
        let since = all.iter().filter(|e| e.kind == DECLARED).map(|e| e.at).max().unwrap_or(0);
        let journal = self.journal_known(&c.id)?;
        let new = journal.iter().filter(|e| e.outcome == JournalOutcome::Kept && e.kind == "line" && e.at > since);
        if new.count() < NEW_LINES || series.running() {
            return Ok(());
        }
        let (Some(print), Some(book)) = (series.print(&c.deck), self.book_print(&c.deck)) else { return Ok(()) };
        let Some(seeds) = series.plan(&c.deck) else { return Ok(()) };
        let question = Question {
            question: QUESTION.to_string(),
            arm_a: "the search seat alone".to_string(),
            arm_b: "the search seat with the kept playbook as its order".to_string(),
            print,
            deals: i32::try_from(seeds.len()).unwrap_or(i32::MAX),
            seeds: seeds.clone(),
            stop: "the series' own sign test, declared in its record".to_string(),
            week: self.0.home.local(now).week,
            book,
        };
        let Ok(d) = gate_ledger::declare(&all, now, &question) else { return Ok(()) };
        self.add_gate(c, &d)?;
        let (target, why) = (d.key.clone(), QUESTION.to_string());
        self.append(&c.id, CampaignEntry { target, why, ..self.entry(kinds::GATE_DECLARED) })?;
        self.play(c, &d, &seeds);
        Ok(())
    }

    /// `run(c, d, plan)`: its verdict is written from this run alone.
    fn play(&self, c: &Campaign, d: &GateEntry, seeds: &[i64]) {
        let Some(series) = self.0.home.series().filter(|_| gate_ledger::run_refusal(d, seeds).is_none()) else {
            return;
        };
        let (own, of, question) = (self.clone(), c.clone(), d.clone());
        // Named before it begins: it may end at once.
        held(&self.0.campaigns.gates).push(d.key.clone());
        let why = series.start(&c.deck, seeds, Box::new(move |v| own.verdict_came(&of, &question, v)));
        if why.is_some() {
            held(&self.0.campaigns.gates).retain(|key| *key != d.key);
        }
    }

    /// `verdictCame(c, d, v, print)`: written only on the declared deck and playbook, and never once Heavy Swarm or Ai is off: the
    /// declared deals may run again later, from the start.
    fn verdict_came(&self, c: &Campaign, d: &GateEntry, v: Option<Verdict>) {
        held(&self.0.campaigns.gates).retain(|key| *key != d.key);
        let Some(v) = v.filter(|_| self.on()) else { return };
        let book = self.book_print(&c.deck).unwrap_or_default();
        let found = Found { pass: v.pass, p: v.p, words: &v.words };
        let of = |all: Vec<GateEntry>| {
            gate_ledger::verdict_of(&all, &d.key, self.now(), &found, &v.print, &book).map_err(str::to_string)
        };
        match self.gates_of(&c.deck).and_then(of) {
            Ok(e) => {
                // Not in the ledger, the same deals run again from the start: its campaign is told of no verdict.
                if let Err(why) = self.add_gate(c, &e) {
                    self.0.home.note(&format!("the gate {} was not written down: {why}", d.key));
                    return;
                }
                let how = if v.pass { "passed: " } else { "did not pass: " };
                let (target, why) = (d.key.clone(), format!("{how}{}", take(&v.words, 300)));
                let line = CampaignEntry { target, why, ..self.entry(kinds::GATE_VERDICT) };
                self.say_unwritten(self.append(&c.id, line));
            }
            Err(why) => self.0.home.note(&format!("the gate {} answers nothing: {why}", d.key)),
        }
    }
}
