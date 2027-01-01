//! "Is it better?" (`shootout/ShootoutAblation.kt`): the person's newest blind answers held out, and each judged by Ai with
//! everything it is handed and without each piece. It begins by the person's own press alone. **Its answers are never trials**:
//! they are kept in a file of their own, and move no rating and no trust. Each hand is judged from what was answered before it.

use neue_core::shootout::bench::shootout_words;
use neue_core::shootout::store::shootout_log::{AiVerdict, StoredTrial};
use neue_core::shootout::store::shootout_paths;
use neue_core::shootout::teach::judge_ablation::{self, AblationLog, HANDS, Run, Variant};

use super::asks::{Asked, Hand, Known, Said, Sat, brief, judge, sat_before};
use super::{Shootouts, then, to_change, why, worker};
use crate::library::base36;
use crate::shell::{App, UNREACHED};

/// What stands in the way of a run is said of it by this.
const WHAT: &str = "Is it better?";

/// A run under way.
struct Running {
    hands: Vec<Sat>,
    /// The hand, and which of the variants it is judged by now.
    at: (usize, usize),
    /// Answers asked for, and those there will be.
    done: (usize, usize),
    run: Run,
    /// The runs kept before it.
    log: AblationLog,
    path: String,
    asked: Option<Asked<AiVerdict>>,
    /// What Ai is told of the deck it is of, and that deck's thread: the page may go on to another.
    known: Known,
    line: u64,
}

/// The run under way, and why the last answer of one failed.
#[derive(Default)]
pub(super) struct Ablation {
    running: Option<Running>,
    trouble: Option<String>,
}

impl Ablation {
    /// The page goes to another deck or opponent: a run goes on (B1150).
    pub(super) fn leaves(&mut self) {
        if self.running.is_none() {
            self.trouble = None;
        }
    }
}

impl Shootouts {
    /// `done`: how far the run under way has come; none while there is none.
    pub fn compared(&self) -> Option<(usize, usize)> {
        self.ablation.running.as_ref().map(|r| r.done)
    }

    /// Why the last answer that failed did.
    pub fn compare_trouble(&self) -> Option<&str> {
        self.ablation.trouble.as_deref()
    }

    /// Why a run cannot begin now, in words (`problem`): never on a connection that could read the answers on the disk.
    pub fn compare_problem(&self, app: &App) -> Option<String> {
        if let Some(why) = self.held_out_problem(app, WHAT) {
            return Some(why);
        }
        if self.target().is_none() {
            return Some("Open Shootout on a saved deck.".to_string());
        }
        let short = judge_ablation::short(self.trials(), HANDS);
        (short > 0).then(|| {
            let more = shootout_words::hands(short);
            format!("It needs {more} more of your blind answers on this deck and target first.")
        })
    }

    fn trials(&self) -> &[StoredTrial] {
        self.log.as_ref().map_or(&[], |log| &log.trials)
    }

    /// `run()`: the hands held out judged again. What it asks of Ai is what the person pressed Run for.
    pub fn compare_judging(&mut self, app: &mut App) {
        if self.ablation.running.is_some() {
            return;
        }
        if let Some(why) = self.compare_problem(app) {
            return app.note(why);
        }
        if app.models.is_none() {
            return app.note(UNREACHED);
        }
        let (Some((deck, opponent)), Some(held)) = (self.target(), judge_ablation::pick(self.trials(), HANDS)) else {
            return;
        };
        let held: Vec<StoredTrial> = held.into_iter().cloned().collect();
        let (Some(known), Some(line)) = (self.known(app), self.line_now()) else { return };
        let path = shootout_paths::ablation(&deck, opponent.as_deref());
        let blank = AblationLog { version: 1, deck, opponent, runs: Vec::new() };
        // Runs that cannot be read are never written over.
        let log = match to_change(app, &path) {
            Ok(None) => Some(blank),
            Ok(Some(text)) if neue_core::kotlin::is_blank(&text) => Some(blank),
            Ok(Some(text)) => judge_ablation::decode(Some(&text)),
            Err(()) => None,
        };
        let Some(log) = log else {
            return app.failed("The runs kept for this deck could not be read, so none is begun over them.");
        };
        let now = (self.clock)();
        let connection = app.settings().ai.connection();
        let named = |c: &neue_core::stored::generated::AiConnection| {
            let label = &c.label;
            if neue_core::kotlin::is_blank(label) { c.provider.clone() } else { label.clone() }
        };
        let run = Run {
            id: format!("a{}", base36(u64::try_from(now).unwrap_or(0))),
            at: now,
            model: connection.map(|c| c.model.clone()),
            connection: connection.map(named),
            hands: held.iter().map(|t| t.id.clone()).collect(),
            said: Vec::new(),
            failed: 0,
            deck_print: self.stand.as_ref().map(|stand| stand.print.clone()).filter(|print| !print.is_empty()),
        };
        let id = run.id.clone();
        let done = (0, held.len() * Variant::ENTRIES.len());
        self.ablation = Ablation {
            running: Some(Running { hands: Vec::new(), at: (0, 0), done, run, log, path, asked: None, known, line }),
            trouble: None,
        };
        self.ask_on(
            line,
            Box::new(move |t| {
                let read = sat_before(t, &held);
                then(move |s, _| match read {
                    // Stopped, and perhaps another begun, meanwhile.
                    _ if s.ablation.running.as_ref().is_none_or(|r| r.run.id != id) => {}
                    Ok(hands) => {
                        if let Some(running) = &mut s.ablation.running {
                            running.hands = hands;
                        }
                        s.compare_next();
                    }
                    Err(thrown) => {
                        s.ablation = Ablation { running: None, trouble: Some(why(&thrown).to_string()) };
                    }
                })
            }),
        );
    }

    /// `stop()`: what it was asked is let go of, and what it has is kept.
    pub fn stop_comparing(&mut self) {
        self.ablation.running = None;
    }

    /// The thread the run is on.
    pub(super) fn comparing_line(&self) -> Option<u64> {
        self.ablation.running.as_ref().map(|running| running.line)
    }

    /// The deck `id` is gone: a run on its hands would write its file again.
    pub(super) fn forget_comparing(&mut self, id: &str) {
        if self.ablation.running.as_ref().is_some_and(|running| running.log.deck == id) {
            self.stop_comparing();
        }
    }

    fn compare_next(&mut self) {
        let Some(running) = &self.ablation.running else { return };
        let Some(sat) = running.hands.get(running.at.0).cloned() else { return self.stop_comparing() };
        let variant = Variant::ENTRIES[running.at.1];
        let known = running.known.at((self.clock)());
        let (id, line) = (running.run.id.clone(), running.line);
        self.ask_on(
            line,
            Box::new(move |t| {
                let made = brief(
                    t,
                    &Hand {
                        p: &sat.p,
                        prediction: (variant != Variant::NoPrediction).then_some(&sat.prediction),
                        as_of: sat.of.at,
                        exclude: Some(&sat.of.id),
                        rubric: variant != Variant::NoRubric,
                        examples: variant != Variant::NoExamples,
                    },
                    &known,
                );
                then(move |s, app| {
                    // Stopped, and perhaps another begun, while it was put together.
                    if s.ablation.running.as_ref().is_none_or(|r| r.run.id != id) {
                        return;
                    }
                    let blocked = s.held_out_problem(app, WHAT);
                    let asked = match (blocked, made) {
                        (Some(why), _) => Err(why),
                        (None, Err(thrown)) => Err(why(&thrown).to_string()),
                        (None, Ok(brief)) => judge(app, brief),
                    };
                    match (asked, &mut s.ablation.running) {
                        (Ok(asked), Some(running)) => running.asked = Some(asked),
                        (Err(why), _) => s.compare_said(app, Err(why)),
                        (_, None) => {}
                    }
                })
            }),
        );
    }

    /// One answer of the run's counted, and the runs written when a hand has all of its own.
    fn compare_said(&mut self, app: &mut App, said: Said<AiVerdict>) {
        let Some(running) = &mut self.ablation.running else { return };
        let (hand, variant) = running.at;
        match said {
            Ok(v) => running.run.said.push(judge_ablation::said(
                &running.hands[hand].of,
                Variant::ENTRIES[variant],
                v.answer.as_deref(),
                v.prefer.as_deref(),
                v.sure,
            )),
            Err(why) => {
                self.ablation.trouble = Some(why);
                running.run.failed += 1;
            }
        }
        running.done.0 += 1;
        running.at = if variant + 1 < Variant::ENTRIES.len() { (hand, variant + 1) } else { (hand + 1, 0) };
        if running.at.1 == 0 {
            let mut log = running.log.clone();
            log.runs.push(running.run.clone());
            let failed = match (&app.folder, judge_ablation::encode(&log)) {
                (Some(root), Ok(text)) => worker::write(root, &running.path, &text),
                (None, _) => None,
                (_, Err(why)) => Some(format!("{why}")),
            };
            crate::ai::ablation::kept(app, &running.path, log);
            if let Some(why) = failed {
                app.failed(format!("The run could not be written: {why}"));
            }
        }
        self.compare_next();
    }

    /// The run's next answer taken in, once it is there. Whether it was.
    pub(super) fn hear_comparing(&mut self, app: &mut App) -> bool {
        let Some(running) = &mut self.ablation.running else { return false };
        let Some(said) = running.asked.as_ref().and_then(Asked::came) else { return false };
        running.asked = None;
        self.compare_said(app, said);
        true
    }
}
