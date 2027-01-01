//! A made-up engine of the crews, the schedules and Heavy Swarm: what it shows, and what each press asked of it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use neue_core::ai::agent_loop::ToolRunner;
use neue_core::ai::chat::Usage;
use neue_core::ai::crew::crew_clearing::EndedCrew;
use neue_core::ai::crew::crew_fold::CrewSnapshot;
use neue_core::ai::crew::crew_form::Fields;
use neue_core::ai::crew::crew_history::CrewHistory;
use neue_core::ai::crew::crew_review::CrewWrite;
use neue_core::ai::crew::routes::{self, Resolved};
use neue_core::ai::report::night::taking::Read;
use neue_core::ai::swarm::campaign::RouteStep;
use neue_core::ai::swarm::day_stop::DayStop;
use neue_core::duel::matches::ai_match::{CueResult, Cut, MatchPlayer};
use neue_core::stored::generated::AiConnection;
use neue_pages::ai::crews::{self, Beat, Campaigns, Engine, Made as Runs, Routed, Row, Standing, Wishes};
use neue_pages::builder::Form;

use super::ai::{Made, open};
use super::window::Window;

/// What a made-up engine shows, and what it was asked to do.
#[derive(Default)]
pub struct Kept {
    pub shown: Vec<(String, CrewSnapshot)>,
    pub cut_off: Option<String>,
    pub profiled: Vec<String>,
    pub tray: Vec<Row>,
    pub writes: Vec<CrewWrite>,
    pub elsewhere: Vec<CrewHistory>,
    pub cleared: Vec<EndedCrew>,
    pub reviewed: u64,
    pub did: Vec<String>,
    pub refuses: Option<String>,
    /// Why no answer to a held draft is carried out, where none is.
    pub answers: Option<String>,
    /// Whether this computer is kept awake, as the person chose it.
    pub awake: bool,
    pub wishes: Option<Wishes>,
    pub beat: Beat,
    pub schedules: Vec<Standing>,
    pub models: Vec<String>,
    pub last: String,
    /// How long the first thing it does takes, in thousandths of a second; each after it a little less.
    pub slow: u64,
    /// A Keep it was asked for goes on for as long as this stands.
    pub keeping: bool,
    pub units: usize,
    pub working: Vec<(String, usize)>,
    /// The reports of the nights, as they were read.
    pub nights: Option<Read>,
    /// How long reading them takes.
    pub takes: std::time::Duration,
    /// What waits for the person because it read outside the app, by its conversation, on the desk of that name.
    pub outside: Vec<(String, Vec<CrewWrite>)>,
    pub desk: Option<String>,
    /// What stops each match's seat's cue, as its crew's Stop does.
    pub seats: Vec<Arc<dyn Fn() + Send + Sync>>,
}

/// A seat under a made-up crew: its cue ended by the crew's Stop has failed, in the words the crews have for it.
struct UnderIt {
    player: Box<dyn MatchPlayer>,
    stopped: Arc<AtomicBool>,
    /// The match's crew and the seat, written down at each cue.
    called: (Acts, String),
}

impl MatchPlayer for UnderIt {
    fn cue(&mut self, text: &str, tools: &mut dyn ToolRunner) -> Result<CueResult, Cut> {
        self.stopped.store(false, Ordering::Relaxed);
        self.called.0.did(self.called.1.clone());
        let answered = self.player.cue(text, tools);
        if self.stopped.load(Ordering::Relaxed) {
            return Ok(CueResult { failed: Some("The check was stopped.".into()), ..CueResult::default() });
        }
        answered
    }

    fn spent_in_cue(&self) -> Usage {
        self.player.spent_in_cue()
    }
}

#[derive(Clone, Default)]
pub struct Acts(pub Arc<Mutex<Kept>>);

impl Acts {
    pub fn at<R>(&self, does: impl FnOnce(&mut Kept) -> R) -> R {
        does(&mut self.0.lock().expect("held"))
    }

    pub fn did(&self, what: String) {
        self.at(|kept| kept.did.push(what));
    }

    pub fn done(&self) -> Vec<String> {
        self.at(|kept| std::mem::take(&mut kept.did))
    }

    /// Done, or refused where it refuses.
    fn says(&self, what: String) -> Result<(), String> {
        self.did(what);
        self.at(|kept| kept.refuses.clone()).map_or(Ok(()), Err)
    }

    /// Something of it is another, and the window hears so.
    pub fn changes(&self, does: impl FnOnce(&mut Kept)) {
        let beat = self.at(|kept| {
            does(kept);
            kept.beat.clone()
        });
        beat.changed();
    }
}

impl Engine for Acts {
    fn with_ai(&self, on: bool, heavy: bool) {
        self.did(format!("with Ai {on} {heavy}"));
    }

    fn shown(&self, of: &str) -> Option<CrewSnapshot> {
        self.at(|kept| kept.shown.iter().find(|(id, _)| id == of).map(|(_, crew)| crew.clone()))
    }

    fn used(&self, _: &str) -> Option<f64> {
        Some(0.856)
    }

    fn cut_off(&self, _: &str) -> Option<String> {
        self.at(|kept| kept.cut_off.clone())
    }

    fn profiled(&self, of: &str) -> bool {
        self.at(|kept| kept.profiled.iter().any(|id| id == of))
    }

    fn working(&self) -> Vec<(String, usize)> {
        self.at(|kept| kept.working.clone())
    }

    fn tray(&self) -> Vec<Row> {
        self.at(|kept| kept.tray.clone())
    }

    fn reply(&self, question: &str, yes: bool) {
        self.did(format!("reply {question} {yes}"));
    }

    fn stop(&self, of: &str) {
        self.did(format!("stop {of}"));
    }

    /// Those named for the deck.
    fn studying(&self, deck: &str) -> Vec<String> {
        self.at(|kept| kept.profiled.iter().filter(|id| id.ends_with(deck)).cloned().collect())
    }

    fn unscheduled(&self, deck: &str) -> Result<bool, String> {
        self.did(format!("unscheduled {deck}"));
        Ok(true)
    }

    fn stop_all(&self) {
        self.did("stop all".to_string());
    }

    fn cancel(&self, of: &str, task: &str) {
        self.did(format!("cancel {of} {task}"));
    }

    fn nights(&self) -> Option<Read> {
        std::thread::sleep(self.at(|kept| kept.takes));
        self.at(|kept| kept.nights.clone())
    }

    fn reviewed(&self) -> u64 {
        self.at(|kept| kept.reviewed)
    }

    fn outside_waits(&self) -> Vec<(String, Vec<CrewWrite>)> {
        self.at(|kept| kept.outside.clone())
    }

    fn desk(&self) -> Option<String> {
        self.at(|kept| kept.desk.clone())
    }

    fn names_desk(&self) -> Option<String> {
        self.at(|kept| kept.desk.clone())
    }

    fn restore(&self, of: &str) {
        self.did(format!("restore {of}"));
    }

    fn resume(&self, of: &str, task: &str) -> Option<String> {
        self.did(format!("resume {of} {task}"));
        self.at(|kept| kept.refuses.clone())
    }

    fn writes(&self, _: &str) -> Vec<CrewWrite> {
        self.at(|kept| kept.writes.clone())
    }

    fn keep(&self, of: &str, n: i32) -> Result<(), String> {
        self.did(format!("keep {of} {n}"));
        while self.at(|kept| kept.keeping) {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        self.at(|kept| kept.refuses.clone()).map_or(Ok(()), Err)
    }

    fn undo(&self, of: &str, n: i32) -> Result<(), String> {
        self.did(format!("undo {of} {n}"));
        self.at(|kept| kept.refuses.clone()).map_or(Ok(()), Err)
    }

    fn gone(&self, conversation: &str) -> Result<(), String> {
        std::thread::sleep(Duration::from_millis(self.at(|kept| kept.slow)));
        self.did(format!("gone {conversation}"));
        Ok(())
    }

    fn elsewhere(&self, _: &str) -> Vec<CrewHistory> {
        self.at(|kept| kept.elsewhere.clone())
    }

    fn cleared(&self, _: &str) -> Vec<EndedCrew> {
        self.at(|kept| kept.cleared.clone())
    }

    fn routed(&self) -> Option<Routed> {
        let no = self.at(|kept| kept.refuses.clone());
        let to = |role: &&'static str| (*role, Resolved::Not(no.clone().unwrap_or_else(|| "no list".into())));
        Some(Routed {
            roles: routes::ROLES.iter().filter(|_| no.is_some()).map(to).collect(),
            priced: false,
            plan: false,
        })
    }

    fn start(&self, form: &Fields) -> Result<(), String> {
        self.did(format!("start {}|{}|{}", form.brief, form.preset, form.minutes));
        self.at(|kept| kept.refuses.clone()).map_or(Ok(()), Err)
    }

    fn keeps_awake(&self) -> bool {
        self.at(|kept| kept.awake)
    }

    fn keep_awake(&self, on: bool) -> Result<(), String> {
        if self.at(|kept| std::mem::replace(&mut kept.awake, on) != on) {
            self.did(format!("kept awake {on}"));
        }
        Ok(())
    }

    fn schedules(&self) -> Vec<Standing> {
        self.at(|kept| kept.schedules.clone())
    }

    fn models(&self, on: &AiConnection) -> Vec<String> {
        self.did(format!("models {}", on.id));
        self.at(|kept| kept.models.clone())
    }

    fn pause(&self, id: &str, paused: bool) -> Result<(), String> {
        self.says(format!("pause {id} {paused}"))
    }

    fn delete(&self, id: &str) -> Result<(), String> {
        self.says(format!("delete {id}"))
    }

    fn confirm(&self, id: &str) -> Result<bool, String> {
        self.says(format!("confirm {id}")).map(|()| true)
    }

    fn take_over(&self, id: &str, device: &str) -> Result<bool, String> {
        self.says(format!("take over {id} for {device}")).map(|()| true)
    }

    fn seat(
        &self,
        player: Box<dyn MatchPlayer>,
        of: &str,
        seat: usize,
        ends: Arc<dyn Fn() + Send + Sync>,
    ) -> Box<dyn MatchPlayer> {
        let stopped = Arc::new(AtomicBool::new(false));
        let over = stopped.clone();
        self.at(|kept| {
            kept.seats.push(Arc::new(move || {
                over.store(true, Ordering::Relaxed);
                ends();
            }));
        });
        Box::new(UnderIt { player, stopped, called: (self.clone(), format!("cue {of} {seat}")) })
    }

    fn forget(&self) {}
}

impl Campaigns for Acts {
    fn last_unit(&self) -> String {
        self.at(|kept| kept.last.clone())
    }

    fn at_work(&self) -> usize {
        self.at(|kept| kept.units)
    }

    fn awake_why(&self) -> Option<String> {
        self.at(|kept| kept.refuses.clone())
    }

    fn study_line(&self, deck: &str) {
        self.did(format!("line {deck}"));
    }

    fn start(
        &self,
        (deck, name): (&str, &str),
        decides: Vec<RouteStep>,
        writes: Vec<RouteStep>,
        stop: Option<DayStop>,
    ) -> Result<(), String> {
        let said = |steps: Vec<RouteStep>| {
            steps.iter().map(|s| format!("{}/{}", s.connection, s.model)).collect::<Vec<_>>().join(",")
        };
        let stop = stop.map(|stop| format!("|{}", stop.cents)).unwrap_or_default();
        self.says(format!("start {deck}|{name}|{}|{}{stop}", said(decides), said(writes)))
    }

    fn stops_at(&self, id: &str, stop: Option<DayStop>) -> Result<(), String> {
        self.says(format!("campaign {id} stops at {:?}", stop.map(|stop| stop.cents)))
    }

    fn pause(&self, id: &str) -> Result<(), String> {
        self.says(format!("campaign pause {id}"))
    }

    fn go_on(&self, id: &str) -> Result<(), String> {
        self.says(format!("campaign go on {id}"))
    }

    fn stop(&self, id: &str) -> Result<(), String> {
        self.says(format!("campaign stop {id}"))
    }

    fn deck_gone(&self, deck: &str) {
        self.did(format!("deck gone {deck}"));
    }

    fn reverse(&self, id: &str, n: i32, keep: bool) -> String {
        self.did(format!("reverse {id} {n} {keep}"));
        "The gates said so.".to_string()
    }

    fn answer(&self, id: &str, n: i32, keep: bool, why: &str) -> Result<String, String> {
        self.did(format!("answer {id} {n} {keep} {why}"));
        self.at(|kept| kept.answers.clone()).map_or_else(|| Ok(if keep { "Kept." } else { "Undone." }.to_string()), Err)
    }

    fn agree(&self, id: &str, n: i32) -> Result<(), String> {
        self.says(format!("agree {id} {n}"))
    }

    fn switched(&self, on: bool) {
        let wait = self.at(|kept| {
            let wait = kept.slow;
            kept.slow = wait.saturating_sub(6);
            wait
        });
        std::thread::sleep(Duration::from_millis(wait));
        let heavy = self.at(|kept| kept.wishes.clone()).and_then(|w| w.seen().prefs.as_ref().map(|p| p.heavy_swarm));
        self.did(format!("switched {on} {}", heavy.unwrap_or_default()));
    }

    fn keep_awake(&self, on: bool) {
        self.did(format!("awake {on}"));
    }

    /// Taken when it is turned on, and refused when it is turned off.
    fn login_start(&self, on: bool) -> Option<String> {
        self.did(format!("login {on}"));
        (!on).then(|| "The system did not let go of it.".into())
    }
}

pub const TALL: (Form, (i32, i32), f32) = (Form::Desk, (1920, 2400), 1.0);

pub fn desk(at: (Form, (i32, i32), f32)) -> (Window, Made, Acts) {
    let (mut w, made) = open(at);
    let acts = over(&mut w);
    (w, made, acts)
}

/// A made-up engine behind the window, and what stands in for Heavy Swarm.
pub fn over(w: &mut Window) -> Acts {
    let acts = Acts::default();
    let engine = acts.clone();
    crews::runs(&mut w.hands.app, |wishes, beat| {
        engine.at(|kept| (kept.wishes, kept.beat) = (Some(wishes), beat));
        Runs { engine: Arc::new(engine.clone()), sleep: None, swarm: Some(Arc::new(engine.clone())), learns: None }
    });
    w.settled();
    acts
}

/// Ticks until `has`: what an engine does is done on threads of its own.
pub fn until(w: &mut Window, what: &str, has: impl Fn(&Window) -> bool) {
    for _ in 0..30_000 {
        w.settled();
        if has(w) {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("never: {what}: {:?}", w.said());
}

/// The row of the menu open that says `words`, chosen.
pub fn choose(w: &mut Window, words: &str) {
    let menu = w.hands.app.menu.as_ref().expect("a menu");
    let row = menu.rows.iter().find(|row| row.entry.label == words).unwrap_or_else(|| panic!("no {words:?}"));
    let ends = format!(":{}", row.key);
    let name = super::ai::called(w, "menu:").into_iter().find(|name| name.ends_with(&ends)).expect("its row");
    w.click(&name);
}
