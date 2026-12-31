//! The Training tab pressed as a window presses it (`TrainingTab.kt`, `MapperTraining.kt`): a trainer of the test's own stands
//! for the person's Python, so what each step is told and does is seen. A round is begun, paused, gone on with and judged; the
//! network in use orders the Mapper's runs and changes none of their boards; and what goes wrong is said.

use neue_pages_common as common;

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::mapper::{DECK, SCOUT, WARD, WRITTEN, app, asked, mapper, never, on, opened, over, over_with, says, until};
use common::window::Window;
use neue_core::duel::mapper::train::gate_set::Stop;
use neue_core::duel::mapper::train::hardware_plan::HardwareProbe;
use neue_core::duel::mapper::train::net_prior::{NetBatch, NetOut, PriorNet};
use neue_core::duel::mapper::train::train_ladder;
use neue_core::duel::mapper::train::train_loop::{self, Exported, TrainHelper, TrainState, Training as Asked};
use neue_core::duel::mapper::train::trainer::{Found, Trainer};
use neue_core::duel::mapper::train::trainer_link::{Done, Step, TrainEvent};
use neue_core::duel::mapper::training_export;
use neue_core::sync::sha256;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::effects::goldfish_deck;
use neue_pages::mapper::training::{Training, train_over};
use neue_pages::shell::PageId;
use neue_profile::DataRoot;

/// What the test's trainer is to do, and what it was asked.
#[derive(Default)]
struct Asks {
    /// No Python is found.
    none: AtomicBool,
    /// It has no torch.
    bare: AtomicBool,
    /// It trains until it is told to stop.
    slow: AtomicBool,
    /// Its network breaks as it is run.
    breaks: AtomicBool,
    probes: AtomicUsize,
    runs: AtomicUsize,
    closed: AtomicBool,
    said: Mutex<Vec<String>>,
}

#[derive(Clone, Default)]
struct Made(Arc<Asks>);

/// A network that scores a position's moves by their place, the last the highest.
struct Net {
    hash: String,
    heads: Vec<String>,
    mean: Vec<f64>,
    of: Arc<Asks>,
}

impl PriorNet for Net {
    fn version(&self) -> i32 {
        1
    }

    fn vocab_hash(&self) -> &str {
        &self.hash
    }

    fn heads(&self) -> &[String] {
        &self.heads
    }

    fn head_mean(&self) -> &[f64] {
        &self.mean
    }

    fn run(&self, batch: &NetBatch) -> NetOut {
        self.of.runs.fetch_add(1, Ordering::SeqCst);
        assert!(!self.of.breaks.load(Ordering::SeqCst), "Network 1 did not run: made to break");
        let place = |i: usize| f32::from(u16::try_from(i % batch.move_count).expect("a few moves"));
        NetOut {
            policy: (0..batch.size * batch.move_count).map(place).collect(),
            value: vec![0.0; batch.size * self.heads.len()],
        }
    }
}

struct Helper(Arc<Asks>);

impl TrainHelper for Helper {
    fn train(&self, what: &Asked<'_>, stop: &Stop, event: &mut dyn FnMut(TrainEvent)) -> Option<TrainEvent> {
        let how = format!("train {:?} batch {} resume {}", what.tier, what.config.batch, what.resume);
        self.0.said.lock().expect("said").push(how);
        let records = fs::read_dir(what.data).expect("a run").flatten();
        let records = records.filter(|f| f.file_name().to_string_lossy().starts_with("records-")).count();
        event(TrainEvent::Start { tier: "S".into(), records: i32::try_from(records).expect("few"), skipped: 0 });
        let at = |step| {
            TrainEvent::Step(Step {
                step,
                loss: 1.25,
                policy_loss: 1.0,
                value_loss: 0.25,
                lr: 3e-4,
                steps_per_second: 9.0,
            })
        };
        event(at(20));
        event(at(40));
        fs::create_dir_all(what.out).expect("a folder");
        fs::write(Path::new(what.out).join("checkpoint.pt"), "weights").expect("written");
        while self.0.slow.load(Ordering::SeqCst) {
            if stop() {
                return Some(TrainEvent::Done(Done { checkpoint: String::new(), finished: false, stopped: true }));
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        Some(TrainEvent::Done(Done { checkpoint: "checkpoint.pt".into(), finished: true, stopped: false }))
    }

    fn export(&self, checkpoint: &str, out: &str) -> Exported {
        let run =
            Path::new(checkpoint).parent().and_then(Path::parent).and_then(Path::parent).expect("train/").join("run");
        let read = |name: &str| fs::read_to_string(run.join(name)).expect("the run's");
        fs::create_dir_all(Path::new(out).parent().expect("nets/")).expect("a folder");
        let hash = sha256::hex_text(&read("vocab.json"))[..16].to_string();
        let heads = training_export::read_heads(&read("heads.json")).expect("heads");
        fs::write(out, format!("{hash}\n{}", heads.join(","))).expect("written");
        Exported { ok: true, vocab_hash: hash, heads, tier: "S".into(), bytes: 4096, error: String::new() }
    }
}

impl Trainer for Made {
    fn python(&self, path: &str) -> Option<Found> {
        self.0.said.lock().expect("said").push(format!("python {path:?}"));
        let found = !self.0.none.load(Ordering::SeqCst);
        found.then(|| Found { command: vec!["made".into()], version: "Python 3.12.0".into() })
    }

    fn missing(&self, _: &Found) -> Result<Vec<&'static str>, String> {
        Ok(if self.0.bare.load(Ordering::SeqCst) { vec!["torch"] } else { Vec::new() })
    }

    fn probe(&self, _: &Found, home: &Path) -> Result<HardwareProbe, String> {
        self.0.probes.fetch_add(1, Ordering::SeqCst);
        assert!(home.is_dir(), "there is a folder to lay the trainer out in");
        Ok(HardwareProbe {
            device: "cpu".into(),
            device_name: String::new(),
            memory_bytes: 8 << 30,
            cpu_cores: 4,
            torch: "9.9".into(),
            steps_per_s: 3.0,
        })
    }

    fn helper(&self, _: &Found, _: &Path) -> Result<Box<dyn TrainHelper>, String> {
        Ok(Box::new(Helper(self.0.clone())))
    }

    fn load(&self, file: &Path, version: i32) -> Result<Rc<dyn PriorNet>, String> {
        let text = fs::read_to_string(file).map_err(|_| format!("Network {version}'s file is missing."))?;
        let (hash, heads) = text.split_once('\n').ok_or("not a network")?;
        let heads: Vec<String> = heads.split(',').map(String::from).collect();
        let mean = vec![0.0; heads.len()];
        Ok(Rc::new(Net { hash: hash.into(), heads, mean, of: self.0.clone() }))
    }

    fn close(&self) {
        self.0.closed.store(true, Ordering::SeqCst);
    }
}

fn train(w: &Window) -> PathBuf {
    w.dir.path().join("data/effects/mapper").join(DECK).join("train")
}

fn training(w: &Window) -> &Training {
    w.hands.app.held::<Training>().expect("the trainer was handed in")
}

fn state(w: &Window) -> Option<TrainState> {
    train_loop::decode_state(&fs::read_to_string(train(w).join("loop.json")).ok()?)
}

/// The tab over the bench's deck, cut to few enough cards that a round of it is mapped in seconds.
fn tab(made: &Made) -> Window {
    let mut w = over(Form::Desk, (1920, 1600), 1.0, PageId::Builder, &WRITTEN);
    train_over(app(&mut w), Arc::new(made.clone()));
    w.go(PageId::Mapper);
    opened(&mut w);
    w.key("n");
    w.settled();
    w
}

fn looked(w: &mut Window) {
    until(w, "Python", |w| training(w).checking.is_none());
}

fn rested(w: &mut Window) {
    until(w, "the round's end", |w| !training(w).running());
    w.settled();
}

fn on_switched(made: &Made) -> Window {
    let mut w = tab(made);
    w.click("mapper:train:on");
    looked(&mut w);
    w
}

// ---- the switch -------------------------------------------------------------------------------------------------------

#[test]
fn nothing_is_run_until_the_person_switches_it_on() {
    let made = Made::default();
    let mut w = tab(&made);
    says(&w, "off until you switch it on");
    says(&w, "Switch it on to look for Python.");
    assert!(made.0.said.lock().expect("said").is_empty(), "no Python is looked for");
    let why = w.why_not("mapper:train:start").expect("off");
    assert!(why.starts_with("The trainer is off. Only the person switches it on"), "{why}");
    assert_eq!(w.why_not("mapper:train:probe").as_deref(), Some("Switch it on, with torch found"));
    w.click("mapper:train:on");
    looked(&mut w);
    assert!(app(&mut w).settings().mapper_train.on);
    says(&w, "Python 3.12.0");
    says(&w, "torch, numpy, onnx and onnxruntime found.");
    says(&w, "8.0 GiB of memory, 4 cores, 3.0 steps a second at tier S (torch 9.9)");
    assert_eq!(made.0.probes.load(Ordering::SeqCst), 1);
    assert!(w.why_not("mapper:train:start").is_none());
    w.click("mapper:train:probe");
    looked(&mut w);
    assert_eq!(made.0.probes.load(Ordering::SeqCst), 2);
    // Nothing is looked for again by itself, whatever tab is shown meanwhile.
    w.key("l");
    w.key("n");
    w.settled();
    assert_eq!(made.0.said.lock().expect("said").len(), 2);
    w.click("mapper:train:off");
    assert!(!app(&mut w).settings().mapper_train.on);
    assert!(w.why_not("mapper:train:start").is_some());
}

#[test]
fn a_python_is_looked_for_where_it_is_typed_and_what_it_lacks_is_said() {
    let made = Made::default();
    made.0.none.store(true, Ordering::SeqCst);
    let mut w = on_switched(&made);
    says(
        &w,
        "No Python 3 found on the PATH. Install Python 3.10 or newer, then pip install torch numpy onnx onnxruntime.",
    );
    let why = w.why_not("mapper:train:start").expect("none");
    assert!(why.starts_with("No Python 3 found"), "{why}");
    w.click("mapper:in:python");
    w.typed(" /made/up/python ");
    w.key("enter");
    looked(&mut w);
    says(&w, "No Python 3 found at /made/up/python.");
    assert_eq!(app(&mut w).settings().mapper_train.python, "/made/up/python");
    assert_eq!(*made.0.said.lock().expect("said"), ["python \"\"", "python \"/made/up/python\""]);
    made.0.none.store(false, Ordering::SeqCst);
    made.0.bare.store(true, Ordering::SeqCst);
    w.click("mapper:train:find");
    looked(&mut w);
    says(&w, "torch not found \u{2014} pip install torch numpy onnx onnxruntime");
    assert_eq!(made.0.probes.load(Ordering::SeqCst), 0, "a machine is measured with torch or not at all");
    let why = w.why_not("mapper:train:start").expect("bare");
    assert!(why.starts_with("torch not found"), "{why}");
}

#[test]
fn the_plan_is_the_probe_s_until_the_person_sets_their_own() {
    let made = Made::default();
    let mut w = on_switched(&made);
    assert!(app(&mut w).settings().mapper_train.plan.is_none());
    assert!(!w.has("mapper:train:batch:0"));
    w.click("mapper:train:tier:2");
    let plan = app(&mut w).settings().mapper_train.plan.clone().expect("theirs");
    assert_eq!((format!("{:?}", plan.tier).as_str(), plan.personal, plan.why.as_str()), ("M", true, "Yours."));
    w.click("mapper:train:batch:3");
    assert_eq!(app(&mut w).settings().mapper_train.plan.as_ref().map(|p| p.batch), Some(256));
    app(&mut w).update_settings(|s| s.mapper_train.plan.as_mut().expect("theirs").workers = 6);
    w.settled();
    says(&w, ", 6 engine workers, ");
    w.click("mapper:train:probe");
    looked(&mut w);
    assert_eq!(
        app(&mut w).settings().mapper_train.plan.as_ref().map(|p| p.batch),
        Some(256),
        "a probe never replaces it"
    );
    w.click("mapper:train:tier:0");
    assert!(app(&mut w).settings().mapper_train.plan.is_none());
}

/// The app opened with the switch on: a Python is looked for as the tab is shown, once, and a machine measured before is not again.
#[test]
fn switched_on_before_it_looks_once_as_the_tab_is_shown() {
    let made = Made::default();
    let mut w = over(Form::Desk, (1920, 1600), 1.0, PageId::Builder, &WRITTEN);
    train_over(app(&mut w), Arc::new(made.clone()));
    let probe = HardwareProbe {
        device: "cpu".into(),
        device_name: String::new(),
        memory_bytes: 8 << 30,
        cpu_cores: 4,
        torch: "9.9".into(),
        steps_per_s: 3.0,
    };
    app(&mut w).update_settings(|s| {
        (s.mapper_train.on, s.mapper_train.probe) = (true, Some(probe));
        s.world.python_path = "/the/world/python".into();
    });
    w.go(PageId::Mapper);
    opened(&mut w);
    assert!(made.0.said.lock().expect("said").is_empty(), "nothing before the tab is shown");
    w.key("n");
    until(&mut w, "Python", |w| training(w).missing.is_some() && training(w).checking.is_none());
    w.settled();
    assert_eq!(
        *made.0.said.lock().expect("said"),
        ["python \"/the/world/python\""],
        "the World's, where none is typed"
    );
    assert_eq!(made.0.probes.load(Ordering::SeqCst), 0);
    // One that is gone when it is looked for again is gone from the page.
    made.0.none.store(true, Ordering::SeqCst);
    w.click("mapper:train:find");
    looked(&mut w);
    assert!(training(&w).python.is_none() && training(&w).missing.is_none());
    says(&w, "No Python 3 found at /the/world/python.");
    // Not again while the tab stays, and again as it is opened: it may have been put there since.
    let asked = made.0.said.lock().expect("said").len();
    w.settled();
    w.settled();
    assert_eq!(made.0.said.lock().expect("said").len(), asked);
    made.0.none.store(false, Ordering::SeqCst);
    w.key("s");
    w.settled();
    w.key("n");
    until(&mut w, "Python", |w| training(w).missing.is_some() && training(w).checking.is_none());
    assert!(training(&w).python.is_some());
}

// ---- a round ------------------------------------------------------------------------------------------------------------

/// The deck cut to what is mapped whole in a moment: a few cards that are written, and blanks.
fn small(w: &mut Window) {
    let b = &mut app(w).builder;
    b.deck.main.retain(|id| ![SCOUT, WARD].contains(&id.0));
    b.deck.extra = Vec::new();
}

#[test]
fn a_round_is_paused_between_two_steps_gone_on_with_and_ends_at_the_gate() {
    let made = Made::default();
    made.0.slow.store(true, Ordering::SeqCst);
    let mut w = on_switched(&made);
    small(&mut w);
    says(&w, "No round yet");
    says(&w, "The curves draw as the trainer reports.");
    w.click("mapper:train:start");
    says(&w, "Pause");
    until(&mut w, "its first steps", |w| training(w).curves.steps.len() == 2);
    says(&w, "Round 1: training");
    says(&w, "Training: step 40, loss 1.25");
    says(&w, "Step 40: loss 1.25 (policy 1.0, value 0.25), 9.0 steps a second.");
    says(&w, "The line is the training loss");
    w.hands.dispatch(Input::Key("period", true, false, false));
    rested(&mut w);
    says(&w, "Paused while training: Resume carries on from the checkpoint.");
    says(&w, "Resume the round");
    let kept = state(&w).expect("kept");
    assert_eq!((kept.round, kept.phase.as_str(), kept.trained), (1, "training", true));
    let log: Vec<(&str, &str)> = kept.log.iter().map(|n| (n.by.as_str(), n.what.as_str())).collect();
    assert!(log.contains(&("person", "Paused the round")), "{log:?}");
    says(&w, "Paused the round");
    made.0.slow.store(false, Ordering::SeqCst);
    w.click("mapper:train:start");
    rested(&mut w);
    let said = made.0.said.lock().expect("said").clone();
    let trained: Vec<&String> = said.iter().filter(|s| s.starts_with("train")).collect();
    assert!(trained[0].ends_with("resume false") && trained[1].ends_with("resume true"), "{trained:?}");
    // The gate judged it, whatever it said of it.
    let ladder =
        train_ladder::decode(&fs::read_to_string(train(&w).join("ladder.json")).expect("kept")).expect("reads");
    assert_eq!((ladder.versions.len(), ladder.gates.len()), (1, 1));
    assert_eq!(state(&w).expect("kept").phase, "idle");
    says(&w, "Network 1 against the hand-written order");
    says(&w, "Network 1");
    says(&w, &format!("{} at 20,000 engine moves each", ladder.gates[0].hands));
    // Its row opens its verdict, and puts it away; so do the keys.
    w.click("mapper:train:network:1");
    assert_eq!(training(&w).chosen, Some(1));
    w.key("escape");
    assert_eq!(training(&w).chosen, None);
    w.key("enter");
    assert_eq!(training(&w).chosen, Some(1), "the newest");
    w.key("enter");
    assert_eq!(training(&w).chosen, None);
    w.key("down");
    assert_eq!(training(&w).chosen, Some(1));
    w.key("down");
    assert_eq!(training(&w).chosen, Some(1), "the last there is");
    w.key("up");
    assert_eq!(training(&w).chosen, None);
    w.click("mapper:train:network:0");
    assert_eq!(training(&w).chosen, None, "the hand-written order has none");
    assert!(train(&w).join("rounds/1/checkpoint.pt").exists(), "the newest round's is kept");
}

/// Its switch turned off as it trains stops it as its own Stop does: it can be gone on with, and nothing begins meanwhile (LATER 58).
#[test]
fn switched_off_it_pauses_the_round() {
    let made = Made::default();
    made.0.slow.store(true, Ordering::SeqCst);
    let mut w = on_switched(&made);
    small(&mut w);
    w.click("mapper:train:start");
    until(&mut w, "its first steps", |w| training(w).curves.steps.len() == 2);
    w.click("mapper:train:off");
    rested(&mut w);
    let kept = state(&w).expect("kept");
    assert_eq!((kept.round, kept.phase.as_str(), kept.trained), (1, "training", true));
    let log: Vec<(&str, &str)> = kept.log.iter().map(|n| (n.by.as_str(), n.what.as_str())).collect();
    assert!(log.contains(&("person", "Paused the round")), "{log:?}");
    assert!(training(&w).refusal(&w.hands.app).is_some_and(|why| why.starts_with("The trainer is off.")));
    made.0.slow.store(false, Ordering::SeqCst);
    w.click("mapper:train:on");
    looked(&mut w);
    w.click("mapper:train:start");
    rested(&mut w);
    let said = made.0.said.lock().expect("said").clone();
    let trained: Vec<&String> = said.iter().filter(|s| s.starts_with("train")).collect();
    assert!(trained.len() == 2 && trained[1].ends_with("resume true"), "{trained:?}");
}

/// A network that waited at the gate as the app closed is judged when the person asks, and nothing else is.
/// The plan's workers map a round's hands and its gate, and what they write is the same with one of them, two or seven: the
/// second round here is ordered by the first one's network, which each worker loads for itself.
#[test]
fn a_round_writes_the_same_records_with_any_number_of_workers() {
    let round = |workers: i32| {
        let made = Made::default();
        let mut w = on_switched(&made);
        small(&mut w);
        w.click("mapper:train:tier:0");
        w.click("mapper:train:tier:1");
        app(&mut w).update_settings(|s| s.mapper_train.plan.as_mut().expect("theirs").workers = workers);
        w.click("mapper:train:start");
        rested(&mut w);
        let read = |name: &str| fs::read_to_string(train(&w).join(name)).unwrap_or_else(|why| panic!("{name}: {why}"));
        let first = [read("run/records-1.jsonl"), read("gate.json"), judged(&read("ladder.json"))];
        // In use, whatever the gate said of it.
        let ladder = train_ladder::decode(&read("ladder.json")).expect("reads");
        let used = train_ladder::TrainLadder { in_use: 1, ..ladder };
        fs::write(train(&w).join("ladder.json"), used.encode().expect("written")).expect("written");
        let runs = made.0.runs.load(Ordering::SeqCst);
        w.click("mapper:train:start");
        rested(&mut w);
        assert!(made.0.runs.load(Ordering::SeqCst) > runs, "the network is asked");
        let read = |name: &str| fs::read_to_string(train(&w).join(name)).unwrap_or_else(|why| panic!("{name}: {why}"));
        (first, [read("run/records-2.jsonl"), judged(&read("ladder.json"))])
    };
    let alone = round(1);
    assert!(alone.0[0].lines().count() > 20 && alone.1[0] != alone.0[0]);
    for workers in [2, 7] {
        assert!(round(workers) == alone, "{workers} workers");
    }
}

/// A ladder without the moments it was written at.
fn judged(ladder: &str) -> String {
    let mut ladder = train_ladder::decode(ladder).expect("reads");
    for v in &mut ladder.versions {
        v.at = 0;
        v.rated.iter_mut().for_each(|r| r.at = 0);
    }
    ladder.gates.iter_mut().for_each(|g| g.at = 0);
    format!("{ladder:?}")
}

#[test]
fn a_network_that_waits_is_judged_when_it_is_asked() {
    let made = Made::default();
    let mut w = on_switched(&made);
    small(&mut w);
    assert!(!w.has("mapper:train:judge"));
    w.click("mapper:train:start");
    rested(&mut w);
    let trained = |made: &Made| made.0.said.lock().expect("said").iter().filter(|s| s.starts_with("train")).count();
    assert_eq!(trained(&made), 1);
    let refused = app(&mut w).with(|t: &mut Training, app| t.gate(app, "person"));
    assert_eq!(refused, Err("No network waits for the gate: a round ends there by itself.".into()));
    // As the files are when the app closed before the verdict.
    let state = fs::read_to_string(train(&w).join("loop.json")).expect("kept");
    let state = state.replace(r#""phase":"idle""#, r#""phase":"gating""#);
    let state =
        if state.contains(r#""phase":"gating""#) { state } else { state.replacen('{', r#"{"phase":"gating","#, 1) };
    let mut state = train_loop::decode_state(&state).expect("reads");
    state.candidate = 1;
    fs::write(train(&w).join("loop.json"), state.encode().expect("a state")).expect("written");
    let mut ladder =
        train_ladder::decode(&fs::read_to_string(train(&w).join("ladder.json")).expect("kept")).expect("reads");
    ladder.gates.clear();
    fs::write(train(&w).join("ladder.json"), ladder.encode().expect("a ladder")).expect("written");
    let to = |w: &mut Window, deck: Option<&str>| {
        app(w).builder.deck_id = deck.map(String::from);
        w.settled();
    };
    to(&mut w, Some("other"));
    until(&mut w, "the other's", |w| training(w).deck_id() == Some("other") && !training(w).reading());
    says(&w, "No round yet");
    let refused = app(&mut w).with(|t: &mut Training, app| t.gate(app, "person"));
    assert!(refused.is_err(), "the other deck has none");
    to(&mut w, Some(DECK));
    until(&mut w, "its own", |w| training(w).state.phase == "gating");
    says(&w, "Judge the candidate");
    w.click("mapper:train:judge");
    assert!(training(&w).running());
    let refused = app(&mut w).with(|t: &mut Training, app| t.gate(app, "person"));
    assert_eq!(refused, Err("A round is running: it ends at the gate by itself.".into()));
    rested(&mut w);
    assert_eq!(trained(&made), 1, "nothing is trained again");
    let ladder =
        train_ladder::decode(&fs::read_to_string(train(&w).join("ladder.json")).expect("kept")).expect("reads");
    assert_eq!(ladder.gates.len(), 1);
    let kept = self::state(&w).expect("kept");
    assert_eq!(kept.phase, "idle");
    assert!(
        kept.log.iter().any(|n| n.by == "person" && n.what == "Asked the gate to judge network 1"),
        "{:?}",
        kept.log
    );
    // With no deck of the library's there is nothing to train or to judge.
    to(&mut w, None);
    let refused = app(&mut w).with(|t: &mut Training, app| (t.start(app, "person"), t.gate(app, "person")));
    assert_eq!(
        refused,
        (Err("Save the deck first: its training is kept with it.".into()), Err("Save the deck first.".into()))
    );
}

/// A round goes on whatever deck is opened, over its own files; the one opened meanwhile is read once it has ended.
#[test]
fn a_round_goes_on_as_another_deck_is_opened() {
    let made = Made::default();
    made.0.slow.store(true, Ordering::SeqCst);
    let mut w = on_switched(&made);
    small(&mut w);
    w.click("mapper:train:start");
    until(&mut w, "its first steps", |w| training(w).curves.steps.len() == 2);
    let refused = app(&mut w).with(|t: &mut Training, app| t.start(app, "person"));
    assert_eq!(refused, Err("A round is running already.".into()));
    app(&mut w).builder.deck_id = Some("other".into());
    w.settled();
    assert!(training(&w).running() && training(&w).deck_id() == Some(DECK), "the round on show is the one that runs");
    assert_eq!(training(&w).curves.steps.len(), 2);
    assert!(!training(&w).pausing());
    app(&mut w).with(|t: &mut Training, _| t.pause("ai"));
    assert!(training(&w).pausing());
    until(&mut w, "the other's", |w| training(w).deck_id() == Some("other") && !training(w).reading());
    assert!(!training(&w).running() && training(&w).curves.steps.is_empty() && training(&w).said.is_none());
    says(&w, "No round yet");
    let kept = state(&w).expect("kept");
    assert_eq!((kept.deck_id.as_str(), kept.phase.as_str()), (DECK, "training"));
    assert!(kept.log.iter().any(|n| n.by == "ai" && n.what == "Paused the round"), "{:?}", kept.log);
    assert!(
        !w.dir.path().join("data/effects/mapper/other/train").exists(),
        "nothing is written for a deck not trained"
    );
}

#[test]
fn a_network_in_use_orders_the_mapper_s_runs_and_changes_no_board() {
    let made = Made::default();
    let mut w = tab(&made);
    small(&mut w);
    let mapped = |w: &mut Window| {
        on(w, |m, app, deck| assert!(m.start_starters(app, deck, true)));
        over_with(w);
        let table = mapper(w).side().starters.clone().expect("a table");
        assert!(table.rows.iter().all(|row| row.complete), "each map is whole");
        let ends: Vec<Vec<String>> = table.rows.iter().map(|row| row.ends.clone()).collect();
        (ends, mapper(w).said.clone().unwrap_or_default())
    };
    let (bare, said) = mapped(&mut w);
    assert!(bare.len() == 5 && !said.contains("rdered by"), "{said}");
    assert_eq!(made.0.runs.load(Ordering::SeqCst), 0);
    // A network of this deck's cards put in use, as the gate would.
    let kit = w.hands.app.held::<neue_pages::effects::Effects>().expect("read").kit(&w.hands.app);
    let deck = goldfish_deck(&w.hands.app);
    let cards: Vec<i32> = deck.main.iter().chain(&deck.extra).map(|c| kit.canonical(*c)).collect();
    let hash = training_export::MapperVocab::new(&cards, &[]).hash();
    let heads = training_export::board_heads();
    fs::create_dir_all(train(&w).join("nets")).expect("a folder");
    let file = train(&w).join("nets/net-1.onnx");
    let net = |hash: &str| fs::write(&file, format!("{hash}\n{}", heads.join(","))).expect("written");
    net(&hash);
    let ladder = r#"{"version":1,"inUse":1,"versions":[{"version":1,"file":"nets/net-1.onnx","promoted":true}]}"#;
    fs::write(train(&w).join("ladder.json"), ladder).expect("written");
    let (ordered, said) = mapped(&mut w);
    assert!(said.ends_with(" Ordered by network 1."), "{said}");
    // A newer one that did not pass its gate is kept beside it, and orders nothing; nor does any where none is in use.
    fs::write(train(&w).join("nets/net-2.onnx"), format!("{hash}\n{}", heads.join(","))).expect("written");
    let two = |used: i32| {
        format!(
            r#"{{"version":1,"inUse":{used},"versions":[{{"version":1,"file":"nets/net-1.onnx","promoted":true}},{{"version":2,"file":"nets/net-2.onnx"}}]}}"#
        )
    };
    fs::write(train(&w).join("ladder.json"), two(1)).expect("written");
    let (_, said) = mapped(&mut w);
    assert!(said.ends_with(" Ordered by network 1."), "{said}");
    fs::write(train(&w).join("ladder.json"), two(0)).expect("written");
    let before = made.0.runs.load(Ordering::SeqCst);
    let (_, said) = mapped(&mut w);
    assert!(!said.contains("rdered by") && made.0.runs.load(Ordering::SeqCst) == before, "{said}");
    fs::write(train(&w).join("ladder.json"), ladder).expect("written");
    assert!(made.0.runs.load(Ordering::SeqCst) > 0);
    assert_eq!(ordered, bare, "it only ever orders them");
    // One of other cards orders nothing, and that is said; one that breaks ends the run in words.
    net(&sha256::hex(b"other cards")[..16]);
    let before = made.0.runs.load(Ordering::SeqCst);
    let (_, said) = mapped(&mut w);
    assert!(said.contains(" Mapped in the hand-written order: Network 1 was trained on another version"), "{said}");
    assert_eq!(made.0.runs.load(Ordering::SeqCst), before);
    net(&hash);
    made.0.breaks.store(true, Ordering::SeqCst);
    let (_, said) = mapped(&mut w);
    assert_eq!(said, "The run failed: Network 1 did not run: made to break");
}

#[test]
fn a_file_of_a_newer_version_is_left_and_no_round_is_begun_over_it() {
    let made = Made::default();
    let mut w = on_switched(&made);
    small(&mut w);
    fs::create_dir_all(train(&w)).expect("a folder");
    let newer = r#"{"version":"two"}"#;
    fs::write(train(&w).join("ladder.json"), newer).expect("written");
    w.key("l");
    w.key("n");
    until(&mut w, "what is kept", |w| training(w).unread().is_some());
    says(&w, "ladder.json could not be read. It is left as it is, and nothing is written over it.");
    w.click("mapper:train:start");
    rested(&mut w);
    says(&w, "ladder.json was written by a newer version and could not be read: nothing is written over it.");
    assert_eq!(fs::read_to_string(train(&w).join("ladder.json")).expect("there"), newer);
}

#[test]
fn what_ends_a_round_from_inside_is_said_and_the_app_goes_on() {
    let made = Made::default();
    let mut w = on_switched(&made);
    small(&mut w);
    // A folder stands where the records are to be written.
    fs::create_dir_all(train(&w).join("run/records-1.jsonl")).expect("a folder");
    w.click("mapper:train:start");
    rested(&mut w);
    says(&w, "The round failed: run/records-1.jsonl could not be");
    assert!(w.why_not("mapper:train:start").is_none(), "it can be begun again");
}

#[test]
fn a_deck_deleted_stops_its_round_and_nothing_of_it_comes_back() {
    let made = Made::default();
    made.0.slow.store(true, Ordering::SeqCst);
    let mut w = on_switched(&made);
    small(&mut w);
    w.click("mapper:train:start");
    until(&mut w, "its first steps", |w| training(w).curves.steps.len() == 2);
    w.click("mapper:train:pause");
    assert!(training(&w).pausing());
    assert_eq!(w.why_not("mapper:train:pause").as_deref(), Some("Pausing"));
    neue_pages::library::delete(app(&mut w), DECK).expect("deleted");
    assert!(!training(&w).running());
    std::thread::sleep(Duration::from_millis(100));
    let root = DataRoot::open_at(&w.dir.path().join("data")).expect("the folder");
    let left = root.files(&format!("effects/mapper/{DECK}")).expect("read");
    assert!(left.is_empty(), "{left:?}");
}

/// The same with nothing said to stop it: the round is still at its steps as its deck goes, and ends after it.
#[test]
fn a_round_still_training_as_its_deck_is_deleted_writes_none_of_it_back() {
    let made = Made::default();
    made.0.slow.store(true, Ordering::SeqCst);
    let mut w = on_switched(&made);
    small(&mut w);
    w.click("mapper:train:start");
    until(&mut w, "its first steps", |w| training(w).curves.steps.len() == 2);
    neue_pages::library::delete(app(&mut w), DECK).expect("deleted");
    assert!(!training(&w).running());
    std::thread::sleep(Duration::from_millis(400));
    let root = DataRoot::open_at(&w.dir.path().join("data")).expect("the folder");
    let left = root.files(&format!("effects/mapper/{DECK}")).expect("read");
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn where_nothing_trains_there_is_no_tab() {
    let mut w = over(Form::Desk, (1920, 1080), 1.0, PageId::Mapper, &WRITTEN);
    opened(&mut w);
    never(&w, "Training");
    w.key("n");
    says(&w, "The network is trained on a computer: this device runs no Python.");
}

// ---- Ai's hands on it --------------------------------------------------------------------------------------------------

/// `AiTrain.kt` over a round: it looks for a Python itself, is told of the round as it runs, pauses it, goes on with it, and has
/// the gate judge a network that waited, with nobody having opened the tab.
#[test]
fn ai_starts_follows_and_pauses_a_round() {
    let made = Made::default();
    made.0.slow.store(true, Ordering::SeqCst);
    let mut w = over(Form::Desk, (1920, 1600), 1.0, PageId::Builder, &WRITTEN);
    train_over(app(&mut w), Arc::new(made.clone()));
    app(&mut w).update_settings(|s| s.mapper_train.on = true);
    small(&mut w);
    let (refused, said) = asked(&mut w, "train_start", "{}");
    assert!(!refused && said.starts_with("Started (or carried on) a round on "), "{said}");
    assert!(said.ends_with("train_status follows it."), "{said}");
    assert_eq!(made.0.probes.load(Ordering::SeqCst), 1);
    until(&mut w, "its first steps", |w| training(w).curves.steps.len() == 2);
    let (_, said) = asked(&mut w, "train_status", "{}");
    assert!(said.contains("round 1, training (running now)."), "{said}");
    assert!(said.contains("\nNow: Training") && said.contains("torch, numpy, onnx and onnxruntime found"), "{said}");
    let (refused, said) = asked(&mut w, "train_tune", r#"{"epochs":2}"#);
    assert!(refused && said.starts_with("A round is running: its settings are tuned between rounds"), "{said}");
    assert_eq!(asked(&mut w, "train_start", "{}"), (true, "A round is running already.".into()));
    assert!(asked(&mut w, "train_gate", "{}").1.starts_with("A round is running: it ends at the gate"));
    assert!(asked(&mut w, "train_pause", "{}").1.starts_with("Pausing: the round stops at its next step"));
    rested(&mut w);
    let log = state(&w).expect("kept").log;
    assert!(log.iter().any(|n| n.by == "ai" && n.what == "Paused the round"), "{log:?}");
    let (_, said) = asked(&mut w, "train_status", "{}");
    assert!(said.contains("training (paused: train_start carries it on)."), "{said}");
    let (refused, said) = asked(&mut w, "train_tune", r#"{"epochs":2,"why":"It was flat"}"#);
    assert!(!refused && said.contains(r#""epochs":2"#), "{said}");
    assert_eq!(training(&w).state.config.epochs, 2, "the tab's too");
    // What the disk refuses is said, and breaks nothing down.
    let (there, aside) = (train(&w).join("loop.json"), train(&w).join("aside"));
    fs::rename(&there, &aside).expect("moved");
    fs::create_dir(&there).expect("made");
    let (refused, said) = asked(&mut w, "train_tune", r#"{"epochs":3}"#);
    assert!(refused && said.contains("loop.json could not be read: "), "{said}");
    assert_eq!(training(&w).state.config.epochs, 2);
    fs::remove_dir(&there).expect("removed");
    fs::rename(&aside, &there).expect("moved back");
    made.0.slow.store(false, Ordering::SeqCst);
    let (_, said) = asked(&mut w, "train_start", "{}");
    assert!(said.ends_with("(round 1 was last)."), "{said}");
    rested(&mut w);
    // As the files are when the app closed before the verdict, and it is another run of the app.
    let mut waits = state(&w).expect("kept");
    (waits.phase, waits.candidate) = ("gating".into(), 1);
    fs::write(train(&w).join("loop.json"), waits.encode().expect("a state")).expect("written");
    // Its ladder has no verdict of it yet: one given would stand (B149).
    let at = train(&w).join("ladder.json");
    let judged = train_ladder::decode(&fs::read_to_string(&at).expect("kept")).expect("reads");
    let versions = judged.versions.iter().cloned().map(|v| train_ladder::NetVersion { rated: None, ..v }).collect();
    let yet = train_ladder::TrainLadder { gates: Vec::new(), attempts: 0, versions, ..judged };
    fs::write(&at, yet.encode().expect("a ladder")).expect("written");
    app(&mut w).with(|t: &mut Training, app| *t = <Training as neue_pages::shell::Held>::make(app));
    train_over(app(&mut w), Arc::new(made.clone()));
    app(&mut w).with(|t: &mut Training, _| {
        t.python = Some(Found { command: vec!["made".into()], version: "Python 3.12.0".into() });
    });
    let (refused, said) = asked(&mut w, "train_gate", "{}");
    assert!(!refused && said.starts_with("Network 1 did not pass the gate against the hand-written order"), "{said}");
    assert!(!asked(&mut w, "eval_heldout", "{}").0);
}
