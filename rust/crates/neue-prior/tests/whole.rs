//! One whole round with the person's own Python (`MapperTrainerCpuTest.kt`, M.md §10's M3), at a tiny scale on the ladder's
//! bench deck, whose every card is written: the held-out hands mapped whole, a round's hands mapped and written as records, the
//! trainer's minutes, its network exported, run here as the search's order with a whole map's boards unchanged, and judged by
//! the gate. It may well not pass the gate: the proof is that every number is computed.
//!
//! Passed over unless `NEUE_TRAINER_PYTHON` names a Python with torch, numpy, onnx and onnxruntime.

use neue_core::duel::mapper::map_work::Crew;
use std::cell::{Cell, RefCell};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use neue_core::duel::effects::goldfish::deck::GoldfishDeck;
use neue_core::duel::mapper::map_search::{self, MapSearch, MovePrior};
use neue_core::duel::mapper::map_work::MapPlan;
use neue_core::duel::mapper::train::gate_set::{self, GateSet, GateSizes, Stop};
use neue_core::duel::mapper::train::hardware_plan;
use neue_core::duel::mapper::train::net_prior::{self, NetBatch, NetOut, NetPrior, PriorNet, SLOTS};
use neue_core::duel::mapper::train::train_loop::{self, Kind, NetLoader, Progress, TrainLoop, TrainSizes, TrainStore};
use neue_core::duel::mapper::train::train_words;
use neue_core::duel::mapper::train::trainer::Trainer;
use neue_core::duel::mapper::train::trainer_link::{TrainConfig, TrainCurves};
use neue_core::duel::search::ladder::bench;
use neue_core::kotlinx;
use neue_prior::Desk;

struct Folder(PathBuf);

impl TrainStore for Folder {
    fn read(&self, rel: &str) -> Option<String> {
        fs::read_to_string(self.0.join(rel)).ok()
    }

    fn write(&self, rel: &str, text: &str) {
        let file = self.0.join(rel);
        fs::create_dir_all(file.parent().expect("a folder")).expect("made");
        fs::write(file, text).expect("written");
    }

    fn delete(&self, rel: &str) {
        let file = self.0.join(rel);
        let _ = if file.is_dir() { fs::remove_dir_all(file) } else { fs::remove_file(file) };
    }

    fn list(&self, rel: &str) -> Vec<String> {
        let files = fs::read_dir(self.0.join(rel)).into_iter().flatten().flatten();
        let mut names: Vec<String> = files.map(|f| f.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    fn path(&self, rel: &str) -> String {
        self.0.join(rel).display().to_string()
    }
}

struct Loads<'a>(&'a Desk);

impl NetLoader for Loads<'_> {
    fn load(&self, path: &str, version: i32) -> Result<Rc<dyn PriorNet>, Option<String>> {
        self.0.load(Path::new(path), version).map_err(Some)
    }
}

/// A network, and how long it was at its answers.
struct Timed {
    net: Rc<dyn PriorNet>,
    asked: Cell<u32>,
    took: Cell<Duration>,
}

impl PriorNet for Timed {
    fn version(&self) -> i32 {
        self.net.version()
    }

    fn vocab_hash(&self) -> &str {
        self.net.vocab_hash()
    }

    fn heads(&self) -> &[String] {
        self.net.heads()
    }

    fn head_mean(&self) -> &[f64] {
        self.net.head_mean()
    }

    fn run(&self, batch: &NetBatch) -> NetOut {
        let begun = Instant::now();
        let out = self.net.run(batch);
        self.took.set(self.took.get() + begun.elapsed());
        self.asked.set(self.asked.get() + 1);
        out
    }
}

/// The network as the search's order: a whole map's boards are the same, and are found sooner or later.
fn ordered(desk: &Desk, l: &TrainLoop<'_>, store: &Folder, set: &GateSet, say: &dyn Fn(&str)) {
    let ladder = l.ladder().expect("reads");
    let first = ladder.by_version(1).expect("made");
    let net = desk.load(Path::new(&store.path(&first.file)), 1).expect("it runs");
    let vocab = l.vocab();
    assert_eq!(net_prior::refusal(&*net, &vocab.hash(), &l.heads()), None);
    let net = Rc::new(Timed { net, asked: Cell::default(), took: Cell::default() });
    let prior: Rc<dyn MovePrior> = Rc::new(NetPrior::new(net.clone(), Rc::new(vocab), SLOTS).expect("fits"));
    let maps = MapPlan::new(
        l.deck.main.clone(),
        l.deck.extra.clone(),
        l.kit,
        120_000,
        map_search::DEFAULT_DEPTH,
        map_search::none(),
    );
    let (mut bare_moves, mut moves) = (0, 0);
    for held in set.hands.iter().take(4) {
        let t = held.deal.table(&maps.main, &maps.extra, l.kit).expect("a deal");
        let mapped = |prior: Rc<dyn MovePrior>| {
            let (budget, ordered, zones_matter) = (120_000, maps.ordered, maps.zones);
            let set = map_search::Settings { budget, ordered, zones_matter, prior, ..map_search::Settings::default() };
            MapSearch::new(l.kit, set).map(&t, &held.deal.fodder_uids(&t))
        };
        let (bare, ordered) = (mapped(map_search::none()), mapped(prior.clone()));
        assert!(bare.complete && ordered.complete);
        let keys = |mapped: &map_search::Mapped| mapped.ends.iter().map(|e| e.key.clone()).collect::<Vec<_>>();
        assert_eq!(keys(&bare), keys(&ordered), "a whole map's boards never change with the order");
        assert_eq!(ordered.prior_refused, 0);
        let front = |mapped: &map_search::Mapped| -> i32 {
            mapped.found().iter().filter(|(key, _)| held.front.contains(key)).map(|(_, at)| at).sum()
        };
        (bare_moves, moves) = (bare_moves + front(&bare), moves + front(&ordered));
    }
    say(&format!("the front found after {moves} engine moves, against {bare_moves}"));
    assert!(net.asked.get() > 0);
    say(&format!("asked {} times, {:?} each", net.asked.get(), net.took.get() / net.asked.get()));
}

#[test]
fn a_whole_round_on_the_processor() {
    let Some(path) = std::env::var("NEUE_TRAINER_PYTHON").ok().filter(|path| !path.trim_ascii().is_empty()) else {
        return;
    };
    let begun = Instant::now();
    let say = |line: &str| println!("[{}s] {line}", begun.elapsed().as_secs());
    let home = tempfile::tempdir().expect("a folder");
    let desk = Desk::default();
    let python = desk.python(&path).expect("a Python there");
    assert_eq!(desk.missing(&python), Ok(Vec::new()), "{}", train_words::INSTALL);
    let probe = desk.probe(&python, &home.path().join("trainer")).expect("measured");
    say(&train_words::probe(&probe));
    let mut plan = hardware_plan::of(&probe, 4);
    (plan.workers, plan.minutes) = (1, 3);
    let scouts = bench::decks().into_iter().find(|deck| deck.id == "scouts").expect("the bench's");
    let kit = bench::kit();
    let mut dealt = GoldfishDeck::new(scouts.main, scouts.extra);
    (dealt.id, dealt.name) = (Some("bench-scouts".into()), scouts.name);
    dealt.fingerprint = format!("bench-{}", bench::print(&kit));
    let sizes = TrainSizes {
        hands: 160,
        budget: 40_000,
        records_per_map: 200,
        records_per_round: 12_000,
        gate: GateSizes { hands: 10, budget: 4_000, exhaustive: 120_000 },
        ..TrainSizes::default()
    };
    let store = Folder(home.path().join("train"));
    let helper = desk.helper(&python, &home.path().join("trainer")).expect("laid out");
    let (curves, phase) = (RefCell::new(TrainCurves::default()), RefCell::new(String::new()));
    let told = |p: Progress| {
        if let Some(e) = p.event.clone() {
            curves.borrow_mut().add(e);
        }
        if *phase.borrow() != p.phase {
            say(&format!("{} {}", p.phase, p.words));
            phase.replace(p.phase.to_string());
        }
    };
    let now = || i64::try_from(SystemTime::now().duration_since(UNIX_EPOCH).expect("past").as_millis()).expect("ms");
    let l = TrainLoop {
        deck: &dealt,
        kit: &kit,
        store: &store,
        helper: &*helper,
        loader: &Loads(&desk),
        plan: &plan,
        sizes,
        confirmed: &[],
        now: &now,
        told: &told,
        crew: Crew::default(),
    };
    let few: TrainConfig = kotlinx::constant(r#"{"epochs":3,"warmupSteps":40,"lr":0.001,"valFraction":0.25}"#);
    l.tune(&few, "person").expect("kept");
    let never: Stop = Rc::new(|| false);
    let end = l.round(&never);
    say(&format!("{:?}: {}", end.kind, end.words));
    assert_eq!(end.kind, Kind::Judged, "{}", end.words);

    let set = gate_set::decode(&store.read(train_loop::GATE).expect("kept")).expect("reads");
    let records = store.read(&train_loop::records(1)).expect("kept");
    let records: Vec<String> = records.lines().map(String::from).collect();
    say(&format!("{} held-out hands, {} records", set.hands.len(), records.len()));
    assert!(set.held_out().leaks(&records).is_empty(), "no record is of a held-out hand");
    assert!(records.len() > 100);
    assert!(!curves.borrow().steps.is_empty() && !curves.borrow().evals.is_empty());
    assert!(curves.borrow().steps.iter().all(|step| step.loss.is_finite()));

    ordered(&desk, &l, &store, &set, &say);
    let ladder = l.ladder().expect("reads");
    let gate = ladder.gates.last().expect("judged");
    say(&train_words::gate(gate));
    assert_eq!(usize::try_from(gate.hands), Ok(set.hands.len()));
    assert!((0.0..=1.0).contains(&gate.p) && (0.0..=1.0).contains(&gate.recall));
    assert!(!gate.value_error.0.is_empty() && gate.value_error.0.iter().all(|(_, error)| error.is_finite()));
}
