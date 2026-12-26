//! `core/duel/mapper/train/TrainLoop.kt`: a round of training: hands dealt and mapped with the network in use, one in four by
//! no network so it never learns only its own echo; the records written; a network trained, exported and put to the gate,
//! which alone decides whether it is used. Every step can stop between two others and go on from `loop.json`.
//!
//! The deck's folder, the trainer's process and the network's runtime are interfaces ([`TrainStore`], [`TrainHelper`],
//! [`NetLoader`]). A round holds the thread it is run on, and its maps are its [`Crew`]'s.
//!
//! Parity lane: `train-loop`.

use crate::duel::mapper::map_work::{Crew, MapPlan};
use crate::duel::mapper::train::net_prior::Copies;
use std::cell::Cell;
use std::rc::Rc;

use super::super::board_read::HEADS as BOARD_HEADS;
use super::super::map_search;
use super::super::map_work;
use super::super::training_export::{self, MapperVocab, board_heads, hash_of};
use super::gate_set::{self, Confirmed, GateRun, GateSet, GateSizes, HeldOut, JSON, Measured, Stop};
use super::hardware_plan::{HardwarePlan, ModelTier};
use super::net_prior::{self, PriorNet};
use super::train_ladder::{self, Against, GateRecord, NetVersion, TrainLadder};
use super::trainer_link::{TrainConfig, TrainEvent, boolean, cut, string};
use crate::duel::effects::goldfish::deck::GoldfishDeck;
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::json::{self, Element};
use crate::kotlin;
use crate::kotlinx::{self, Failure, Map};
use crate::kotlinx_class;

/// `TrainStore`: a deck's training files, by their path under `train/`.
pub trait TrainStore {
    /// `read(rel)`.
    fn read(&self, rel: &str) -> Option<String>;
    /// `write(rel, text)`: whole, so a reader never sees half a file.
    fn write(&self, rel: &str, text: &str);
    /// `delete(rel)`: a file, or a folder and all it holds.
    fn delete(&self, rel: &str);
    /// `list(rel)`: the names in a folder.
    fn list(&self, rel: &str) -> Vec<String>;
    /// `path(rel)`: where the trainer's process finds it.
    fn path(&self, rel: &str) -> String;
}

/// `Exported`: what the trainer's export said.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Exported {
    /// It was made, and answers as it did before.
    pub ok: bool,
    /// The vocabulary stamped in it.
    pub vocab_hash: String,
    /// Its value heads.
    pub heads: Vec<String>,
    /// Its size.
    pub tier: String,
    /// The file's bytes.
    pub bytes: i64,
    /// Why not.
    pub error: String,
}

impl Exported {
    /// `Exported.parse(line)`.
    #[must_use]
    pub fn parse(line: &str) -> Self {
        let failed = |error: String| Self { error, ..Self::default() };
        let Ok(Element::Object(o)) = json::parse_strict(kotlin::trim(line)) else { return failed(cut(line)) };
        let s = |key: &str| string(&o, key).to_string();
        if string(&o, "event") != "exported" {
            return failed(if kotlin::is_blank(string(&o, "message")) { cut(line) } else { s("message") });
        }
        let ok = boolean(o.get("ok")) == Some(true);
        let long = |e: &Element| {
            let text = e.content()?.trim_matches([' ', '\n', '\r', '\t']);
            json::decode_long(&Element::literal(text)).ok()
        };
        let off = o.get("fp32_max_abs_diff").and_then(Element::content).unwrap_or("null");
        Self {
            ok,
            vocab_hash: s("vocab_hash"),
            heads: string(&o, "heads").split(',').filter(|h| !h.is_empty()).map(str::to_string).collect(),
            tier: s("tier"),
            bytes: o.get("bytes").and_then(long).unwrap_or(0),
            error: if ok {
                String::new()
            } else {
                format!("The exported network did not match PyTorch's within its tolerance (fp32 {off}).")
            },
        }
    }
}

/// What a round is trained with.
#[derive(Debug, Clone, PartialEq)]
pub struct Training<'a> {
    /// The run's folder, where the process finds it.
    pub data: &'a str,
    /// Where it writes.
    pub out: &'a str,
    /// The network's size.
    pub tier: ModelTier,
    /// The settings.
    pub config: &'a TrainConfig,
    /// It goes on from the checkpoint.
    pub resume: bool,
}

/// `TrainHelper`: the trainer's process.
pub trait TrainHelper {
    /// `train(…)`: each line it prints handed to `event`, `stop` asked while it runs; the last `Done` or `Failed`, or none.
    fn train(&self, what: &Training<'_>, stop: &Stop, event: &mut dyn FnMut(TrainEvent)) -> Option<TrainEvent>;
    /// `export(checkpoint, out)`.
    fn export(&self, checkpoint: &str, out: &str) -> Exported;
}

/// `NetLoader`: a network's file loaded as a version, or why not where it is said.
pub trait NetLoader {
    /// `load(path, version)`.
    ///
    /// # Errors
    ///
    /// It could not be loaded.
    fn load(&self, path: &str, version: i32) -> Result<Rc<dyn PriorNet>, Option<String>>;

    /// What makes the same network again on each worker's thread; none leaves the maps it orders to one.
    fn copies(&self, _path: &str, _version: i32) -> Option<Copies> {
        None
    }
}

kotlinx_class! {
    /// `TrainNote`: a line of the run's log.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TrainNote {
        /// When.
        "at" => pub at: i64 = 0,
        /// Who.
        "by" => pub by: String = LOOP.to_string(),
        /// What.
        "what" => pub what: String = String::new(),
    }
}

/// `TrainSizes`: how much a round maps and the gate measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrainSizes {
    /// Hands dealt a round.
    pub hands: i32,
    /// Engine moves a map may spend.
    pub budget: i32,
    /// Records a map writes at most.
    pub records_per_map: usize,
    /// Records a round writes at most.
    pub records_per_round: usize,
    /// Rounds whose records the trainer reads.
    pub window: i32,
    /// The gate's.
    pub gate: GateSizes,
}

impl Default for TrainSizes {
    fn default() -> Self {
        Self {
            hands: 200,
            budget: 60_000,
            records_per_map: 300,
            records_per_round: 60_000,
            window: 8,
            gate: GateSizes {
                hands: gate_set::HANDS,
                budget: gate_set::GATE_BUDGET,
                exhaustive: gate_set::EXHAUSTIVE_BUDGET,
            },
        }
    }
}

/// `TrainState.VERSION`.
pub const VERSION: i32 = 1;
/// `TrainState.IDLE`.
pub const IDLE: &str = "idle";
/// `TrainState.MAPPING`.
pub const MAPPING: &str = "mapping";
/// `TrainState.TRAINING`.
pub const TRAINING: &str = "training";
/// `TrainState.EXPORTING`.
pub const EXPORTING: &str = "exporting";
/// `TrainState.GATING`.
pub const GATING: &str = "gating";
/// `TrainState.PERSON`.
pub const PERSON: &str = "person";
/// `TrainState.AI`.
pub const AI: &str = "ai";
/// `TrainState.LOOP`.
pub const LOOP: &str = "loop";
/// `TrainState.LOG`: the lines kept.
pub const LOG: usize = 200;

kotlinx_class! {
    /// `TrainState`: where the loop stands.
    #[derive(Debug, Clone, PartialEq)]
    pub struct TrainState {
        /// The shape's version.
        "version" always => pub version: i32 = VERSION,
        /// The deck.
        "deckId" => pub deck_id: String = String::new(),
        /// The round begun last.
        "round" => pub round: i32 = 0,
        /// The step it is at.
        "phase" => pub phase: String = IDLE.to_string(),
        /// The version it makes.
        "candidate" => pub candidate: i32 = 0,
        /// Its training began, so going on is from the checkpoint.
        "trained" => pub trained: bool = false,
        /// The records it wrote.
        "records" => pub records: i32 = 0,
        /// The settings.
        "config" => pub config: TrainConfig = TrainConfig::default(),
        /// What the last step said.
        "said" => pub said: String = String::new(),
        /// The run's log.
        "log" => pub log: Vec<TrainNote> = Vec::new(),
        /// When it was written.
        "at" => pub at: i64 = 0,
    }
}

impl TrainState {
    /// `TrainState(deckId = …)`.
    #[must_use]
    pub fn new(deck_id: &str) -> Self {
        Self { deck_id: deck_id.to_string(), ..kotlinx::constant("{}") }
    }

    /// `noted(by, what, at)`.
    #[must_use]
    pub fn noted(mut self, by: &str, what: &str, at: i64) -> Self {
        self.log.push(TrainNote { at, by: by.to_string(), what: what.to_string() });
        let over = self.log.len().saturating_sub(LOG);
        self.log.drain(..over);
        self
    }

    /// `encode()`.
    ///
    /// # Errors
    ///
    /// Never: a number that is not finite is written too.
    pub fn encode(&self) -> Result<String, Failure> {
        kotlinx::encode(self, &JSON)
    }
}

/// `TrainState.decode(text)`.
#[must_use]
pub fn decode_state(text: &str) -> Option<TrainState> {
    kotlinx::decode(text, &JSON).ok()
}

/// `TrainState.words(phase)`.
#[must_use]
pub fn words(phase: &str) -> &'static str {
    match phase {
        MAPPING => "Mapping hands",
        TRAINING => "Training",
        EXPORTING => "Exporting the network",
        GATING => "At the gate",
        _ => "Idle",
    }
}

/// `TrainLoop.Progress`: what is happening, as it happens.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Progress {
    /// The step.
    pub phase: &'static str,
    /// How far it has got.
    pub done: i32,
    /// Of how many; 0 when not counted.
    pub total: i32,
    /// The trainer's line.
    pub event: Option<TrainEvent>,
    /// In words.
    pub words: String,
}

/// `TrainLoop.Outcome.Kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `JUDGED`: a verdict was reached.
    Judged,
    /// `PAUSED`: it goes on later.
    Paused,
    /// `FAILED`.
    Failed,
    /// `NOTHING`: there was nothing to do.
    Nothing,
}

/// `TrainLoop.Outcome`: how a call ended.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    /// How.
    pub kind: Kind,
    /// In words.
    pub words: String,
    /// The verdict, where one was reached.
    pub gate: Option<GateRecord>,
}

impl Outcome {
    fn new(kind: Kind, words: impl Into<String>) -> Self {
        Self { kind, words: words.into(), gate: None }
    }
}

/// `TrainLoop.STATE`.
pub const STATE: &str = "loop.json";
/// `TrainLoop.LADDER`.
pub const LADDER: &str = "ladder.json";
/// `TrainLoop.GATE`.
pub const GATE: &str = "gate.json";
/// `TrainLoop.RUN`: what the trainer reads.
pub const RUN: &str = "run";
/// `TrainLoop.VOCAB`.
pub const VOCAB: &str = "run/vocab.json";
/// `TrainLoop.HEADS`.
pub const HEADS: &str = "run/heads.json";
/// `TrainLoop.ROUNDS`.
pub const ROUNDS: &str = "rounds";
/// `TrainLoop.NETS`.
pub const NETS: &str = "nets";
/// `TrainLoop.CHECKPOINT`.
pub const CHECKPOINT: &str = "checkpoint.pt";
/// `TrainLoop.GATE_BUILD`: the step before a round's first.
pub const GATE_BUILD: &str = "gate-set";
/// `TrainLoop.NO_PRIOR_EVERY`: one map in this many is made with no network.
pub const NO_PRIOR_EVERY: usize = 4;
/// `TrainLoop.TRAIN_SEED`: where the rounds' seeds begin, far from the gate's.
pub const TRAIN_SEED: i64 = 0x7A41_0000;

/// `TrainLoop.records(round)`.
#[must_use]
pub fn records(round: i32) -> String {
    format!("{RUN}/records-{round}.jsonl")
}

/// `TrainLoop.roundDir(round)`.
#[must_use]
pub fn round_dir(round: i32) -> String {
    format!("{ROUNDS}/{round}")
}

/// `TrainLoop.net(version)`.
#[must_use]
pub fn net(version: i32) -> String {
    format!("{NETS}/net-{version}.onnx")
}

/// `TrainLoop.roundSeed(round)`: never the gate's.
#[must_use]
pub fn round_seed(round: i32) -> i64 {
    TRAIN_SEED + i64::from(round)
}

/// The round a file of records is of.
fn round_of(name: &str) -> Option<i32> {
    let digits = name.strip_prefix("records-")?.strip_suffix(".jsonl")?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) { None } else { digits.parse().ok() }
}

/// `TrainLoop`: one deck's training.
pub struct TrainLoop<'a> {
    /// The deck.
    pub deck: &'a GoldfishDeck,
    /// What the engine plays it with.
    pub kit: &'a GoldfishKit,
    /// Its files.
    pub store: &'a dyn TrainStore,
    /// The trainer's process.
    pub helper: &'a dyn TrainHelper,
    /// The network's runtime.
    pub loader: &'a dyn NetLoader,
    /// How this machine trains.
    pub plan: &'a HardwarePlan,
    /// How much.
    pub sizes: TrainSizes,
    /// The boards the person kept.
    pub confirmed: &'a [Confirmed],
    /// The time.
    pub now: &'a dyn Fn() -> i64,
    /// Told what is happening.
    pub told: &'a dyn Fn(Progress),
    /// Who maps: the plan's workers.
    pub crew: Crew,
}

const WHOLE_MAPS: &str = "Mapping the held-out hands, each exhaustively";

/// The network a round's maps are ordered by, and what makes it again for each worker.
type InUse = (Rc<dyn PriorNet>, Option<Copies>);

/// What a run was mapped with.
struct Run {
    vocab: Rc<MapperVocab>,
    heads: Vec<String>,
}

impl TrainLoop<'_> {
    fn id(&self) -> &str {
        self.deck.id.as_deref().unwrap_or("")
    }

    /// `state()`: none when the file is there and this build cannot read it.
    #[must_use]
    pub fn state(&self) -> Option<TrainState> {
        self.store.read(STATE).map_or_else(|| Some(TrainState::new(self.id())), |t| decode_state(&t))
    }

    /// `ladder()`: none when the file is there and this build cannot read it.
    #[must_use]
    pub fn ladder(&self) -> Option<TrainLadder> {
        self.store.read(LADDER).map_or_else(|| Some(TrainLadder::new(self.id())), |t| train_ladder::decode(&t))
    }

    /// `vocab()`: the run's last, with the deck's new cards after them.
    #[must_use]
    pub fn vocab(&self) -> MapperVocab {
        let previous = self.store.read(VOCAB).and_then(|t| training_export::read_vocab(&t)).unwrap_or_default();
        let cards: Vec<i32> = self.deck.main.iter().chain(&self.deck.extra).map(|c| self.kit.canonical(*c)).collect();
        MapperVocab::new(&cards, &previous)
    }

    /// `heads()`: the run's last, with any new one after them.
    #[must_use]
    pub fn heads(&self) -> Vec<String> {
        let previous = self.store.read(HEADS).and_then(|t| training_export::read_heads(&t)).unwrap_or_default();
        training_export::grown_heads(&board_heads(), &previous)
    }

    fn run(&self) -> Run {
        Run { vocab: Rc::new(self.vocab()), heads: self.heads() }
    }

    fn tell(&self, phase: &'static str, done: i32, total: usize, words: &str) {
        let total = i32::try_from(total).unwrap_or(i32::MAX);
        (self.told)(Progress { phase, done, total, event: None, words: words.to_string() });
    }

    /// `gateSet(stop)`: the set kept when it is this deck's as it is, else made again; none when stopped.
    #[must_use]
    pub fn gate_set(&self, stop: &Stop) -> Option<GateSet> {
        let print = gate_set::print(self.deck, self.kit, &self.sizes.gate);
        let kept = self.store.read(GATE).and_then(|t| gate_set::decode(&t));
        if let Some(kept) = kept.filter(|k| k.print == print && k.version == gate_set::VERSION) {
            return Some(kept);
        }
        self.tell(GATE_BUILD, 0, 0, WHOLE_MAPS);
        let mut mapped = 0;
        let mut done = || {
            mapped += 1;
            self.tell(GATE_BUILD, mapped, 0, WHOLE_MAPS);
        };
        let set = gate_set::build(
            self.deck,
            self.kit,
            &self.sizes.gate,
            (self.plan.workers.max(1), &self.crew),
            stop,
            &mut done,
        )?;
        self.keep(GATE, set.encode());
        Some(set)
    }

    /// `text` in `rel`; what cannot be written leaves the file as it is, and the next start goes on from there.
    fn keep(&self, rel: &str, text: Result<String, Failure>) {
        if let Ok(text) = text {
            self.store.write(rel, &text);
        }
    }

    fn put(&self, st: &TrainState) {
        self.keep(STATE, st.encode());
    }

    fn save(&self, st: &mut TrainState) {
        self.put(&TrainState { at: (self.now)(), ..st.clone() });
    }

    /// `note(by, what)`: written to the run's log.
    pub fn note(&self, by: &str, what: &str) {
        if let Some(st) = self.state() {
            self.put(&st.noted(by, what, (self.now)()));
        }
    }

    /// `tune(config, by)`: the settings held inside their bounds, and logged.
    #[must_use]
    pub fn tune(&self, config: &TrainConfig, by: &str) -> Option<TrainConfig> {
        let st = self.state()?;
        let c = config.bounded();
        let st = TrainState { config: c.clone(), ..st };
        self.put(&st.noted(by, &format!("Set the training: {}", c.json()), (self.now)()));
        Some(c)
    }

    fn paused(&self, st: &TrainState, words: &str) -> Outcome {
        self.save(&mut TrainState { said: words.to_string(), ..st.clone() });
        Outcome::new(Kind::Paused, words)
    }

    fn failed(&self, st: &TrainState, words: impl Into<String>) -> Outcome {
        let words = words.into();
        let st = TrainState { said: words.clone(), ..st.clone() };
        self.save(&mut st.noted(LOOP, &words, (self.now)()));
        Outcome::new(Kind::Failed, words)
    }

    /// `round(stop)`: one round from wherever the last stopped, through the gate.
    #[must_use]
    pub fn round(&self, stop: &Stop) -> Outcome {
        let Some(ladder) = self.ladder() else { return unreadable(LADDER) };
        let Some(mut st) = self.state() else { return unreadable(STATE) };
        if st.phase == IDLE {
            let (round, candidate) = (st.round.wrapping_add(1), ladder.next());
            st = TrainState {
                round,
                phase: MAPPING.to_string(),
                candidate,
                trained: false,
                records: 0,
                said: String::new(),
                at: (self.now)(),
                ..st
            }
            .noted(LOOP, &format!("Round {round} began: network {candidate}"), (self.now)());
            self.save(&mut st);
        }
        let Some(set) = self.gate_set(stop) else {
            return self.paused(&st, "Stopped while the held-out hands were mapped: they are mapped again on Resume.");
        };
        if st.phase == MAPPING
            && let Some(end) = self.mapping(&mut st, &ladder, &set, stop)
        {
            return end;
        }
        if stop() {
            return self.paused(&st, "Paused before training: Resume carries on.");
        }
        if st.phase == TRAINING
            && let Some(end) = self.training(&mut st, stop)
        {
            return end;
        }
        if stop() {
            return self.paused(&st, "Paused before export: Resume carries on.");
        }
        if st.phase == EXPORTING
            && let Some(end) = self.exporting(&mut st)
        {
            return end;
        }
        if stop() {
            return self.paused(&st, "Paused before the gate: Resume or Judge carries on.");
        }
        self.gate(stop)
    }

    /// The round's hands mapped and its records written; how the round ended, where it did.
    fn mapping(&self, st: &mut TrainState, ladder: &TrainLadder, set: &GateSet, stop: &Stop) -> Option<Outcome> {
        let run = self.run();
        self.write_if_changed(VOCAB, &run.vocab.json());
        self.write_if_changed(HEADS, &training_export::heads(&run.heads));
        let (in_use, why) = self.in_use(ladder, &run);
        let held = set.held_out();
        let lines = self.map_round(st.round, &held, in_use.as_ref(), &run, stop);
        if let Some((net, _)) = &in_use {
            net.close();
        }
        let Some(lines) = lines else {
            return Some(self.paused(st, "Stopped while mapping: the round's hands are mapped again on Resume."));
        };
        let leaks = held.leaks(&lines);
        if !leaks.is_empty() {
            // Where Kotlin's `check` throws, in the words its page says then: nothing is kept of it.
            let words = format!("The round failed: a record of a held-out hand: {}", leaks.len());
            return Some(Outcome::new(Kind::Failed, words));
        }
        let round = st.round;
        if lines.is_empty() {
            let words = format!("No map of round {round} was complete within its budget: nothing to train on.");
            self.save(&mut TrainState { phase: IDLE.to_string(), said: words.clone(), ..st.clone() });
            return Some(Outcome::new(Kind::Nothing, words));
        }
        self.store.write(&records(round), &(lines.join("\n") + "\n"));
        for name in self.store.list(RUN) {
            if round_of(&name).is_some_and(|r| r <= round.wrapping_sub(self.sizes.window)) {
                self.store.delete(&format!("{RUN}/{name}"));
            }
        }
        let words = format!("Mapped round {round}: {} records", lines.len());
        *st = TrainState {
            phase: TRAINING.to_string(),
            records: i32::try_from(lines.len()).unwrap_or(i32::MAX),
            said: why.map_or_else(|| format!("{words}."), |why| format!("{words}. {why}")),
            ..st.clone()
        }
        .noted(LOOP, &words, (self.now)());
        self.save(st);
        None
    }

    fn training(&self, st: &mut TrainState, stop: &Stop) -> Option<Outcome> {
        let out = round_dir(st.round);
        let resume = st.trained;
        if !resume {
            self.store.delete(&out);
        }
        st.trained = true;
        self.save(st);
        let config = TrainConfig { batch: self.plan.batch, max_minutes: self.plan.minutes, ..st.config.clone() };
        let config = config.bounded();
        let (data, out) = (self.store.path(RUN), self.store.path(&out));
        let what = Training { data: &data, out: &out, tier: self.plan.tier, config: &config, resume };
        let mut event = |e: TrainEvent| {
            (self.told)(Progress { phase: TRAINING, event: Some(e), ..Progress::default() });
        };
        match self.helper.train(&what, stop, &mut event) {
            Some(TrainEvent::Failed(why)) => return Some(self.failed(st, format!("Training failed: {why}"))),
            Some(TrainEvent::Done(end)) if end.stopped => {
                return Some(self.paused(st, "Paused while training: Resume carries on from the checkpoint."));
            }
            Some(TrainEvent::Done(end)) if !end.finished => {
                let words = format!(
                    "The round ran out of its {} minutes: Resume carries on from the checkpoint.",
                    config.max_minutes
                );
                return Some(self.paused(st, &words));
            }
            Some(TrainEvent::Done(_)) => {}
            _ => return Some(self.failed(st, "The trainer ended without saying it was done.")),
        }
        self.next_phase(st, EXPORTING, &format!("Trained round {}", st.round));
        None
    }

    fn next_phase(&self, st: &mut TrainState, phase: &str, what: &str) {
        *st = TrainState { phase: phase.to_string(), ..st.clone() }.noted(LOOP, what, (self.now)());
        self.save(st);
    }

    fn exporting(&self, st: &mut TrainState) -> Option<Outcome> {
        let words = format!("Exporting network {} and checking it against PyTorch", st.candidate);
        self.tell(EXPORTING, 0, 0, &words);
        let file = net(st.candidate);
        let checkpoint = self.store.path(&format!("{}/{CHECKPOINT}", round_dir(st.round)));
        let x = self.helper.export(&checkpoint, &self.store.path(&file));
        if !x.ok {
            return Some(self.failed(st, format!("The export failed: {}", x.error)));
        }
        // Held to the files the round was trained on, whatever the deck has become since.
        let vocab = self.store.read(VOCAB).map(|t| hash_of(&t));
        let heads = self.store.read(HEADS).and_then(|t| training_export::read_heads(&t));
        if Some(&x.vocab_hash) != vocab.as_ref() || Some(&x.heads) != heads.as_ref() {
            return Some(self.failed(
                st,
                format!(
                    "The exported network was trained on another vocabulary or other heads than the run's ({}, {}).",
                    x.vocab_hash,
                    vocab.as_deref().unwrap_or("null")
                ),
            ));
        }
        let Some(ladder) = self.ladder() else { return Some(unreadable(LADDER)) };
        let made = NetVersion {
            version: st.candidate,
            file,
            vocab_hash: x.vocab_hash,
            heads: x.heads,
            tier: x.tier,
            round: st.round,
            records: st.records,
            rated: None,
            promoted: false,
            gate_set: String::new(),
            recall: Map::default(),
            value_error: Map::default(),
            at: (self.now)(),
        };
        self.keep(LADDER, ladder.made(made).encode());
        self.next_phase(st, GATING, &format!("Exported network {} ({} KB)", st.candidate, x.bytes / 1024));
        None
    }

    /// `gate(stop)`: the network waiting there, judged on the held-out hands against the one in use where that one runs on
    /// this deck, else the hand-written order; in use from now on only when it passes.
    #[must_use]
    pub fn gate(&self, stop: &Stop) -> Outcome {
        let Some(st) = self.state() else { return unreadable(STATE) };
        if st.phase != GATING {
            return Outcome::new(Kind::Nothing, "No network waits for the gate: a round ends there by itself.");
        }
        let Some(ladder) = self.ladder() else { return unreadable(LADDER) };
        let Some(made) = ladder.by_version(st.candidate) else {
            return self.failed(&st, format!("Network {} is not on the ladder: export it again.", st.candidate));
        };
        // Judged already, and the app closed before the round was put away: its verdict stands, and is not asked for again
        // against itself (B149).
        if let Some(record) = ladder.gates.iter().rfind(|g| g.candidate == made.version) {
            return self.put_away(&st, record.clone());
        }
        let run = self.run();
        if made.vocab_hash != run.vocab.hash() || made.heads != run.heads {
            // It reads another deck's cards, so it is never judged on this one's hands.
            let words = format!(
                "The deck changed since network {} was trained: it was not judged, and stays a file. The next round trains on the deck as it is.",
                made.version
            );
            let st = TrainState { phase: IDLE.to_string(), said: words.clone(), ..st };
            self.save(&mut st.noted(LOOP, &words, (self.now)()));
            return Outcome::new(Kind::Nothing, words);
        }
        let Some(set) = self.gate_set(stop) else {
            return self.paused(&st, "Stopped while the held-out hands were mapped.");
        };
        if gate_set::too_few(&set) {
            let words = format!("Only {} held-out hands could be mapped whole", set.hands.len());
            self.tell(GATING, 0, 0, &words);
        }
        let candidate = match self.loader.load(&self.store.path(&made.file), made.version) {
            Ok(net) => net,
            Err(why) => {
                return self.failed(&st, why.unwrap_or_else(|| "The network could not be loaded.".to_string()));
            }
        };
        let end = self.judge(&st, &ladder, made, &candidate, &run, &set, stop);
        candidate.close();
        end
    }

    #[allow(clippy::too_many_arguments)]
    fn judge(
        &self,
        st: &TrainState,
        ladder: &TrainLadder,
        made: &NetVersion,
        candidate: &Rc<dyn PriorNet>,
        run: &Run,
        set: &GateSet,
        stop: &Stop,
    ) -> Outcome {
        const STOPPED: &str = "Stopped at the gate: Judge carries on.";
        if let Some(why) = net_prior::refusal(&**candidate, &run.vocab.hash(), &run.heads) {
            return self.failed(st, why);
        }
        let gate = GateRun::new(set, self.deck, self.kit, run.vocab.clone()).on(&self.crew);
        let copies = self.copies(made);
        let words = format!("Mapping the held-out hands with network {}", made.version);
        self.tell(GATING, 0, set.hands.len(), &words);
        let mapped = Cell::new(0);
        let mut done = || {
            mapped.set(mapped.get() + 1);
            self.tell(GATING, mapped.get(), set.hands.len(), &words);
        };
        let Some(measured) = gate.measure(candidate, copies.as_ref(), stop, &mut done) else {
            return self.paused(st, STOPPED);
        };
        let mut judged = set.heads();
        judged.retain(|h| candidate.heads().contains(h));
        let Some(against) = self.against(ladder, candidate, run, set, &gate, &judged, stop) else {
            return self.paused(st, STOPPED);
        };
        let Some(regressed) = gate.regressions(candidate, copies.as_ref(), self.confirmed, stop) else {
            return self.paused(st, STOPPED);
        };
        let attempts = ladder.attempts.wrapping_add(1);
        let asked = Measured { recall: measured.recall.clone(), value_error: among(&measured.value_error, &judged) };
        let error = among(&against.error, &judged);
        let verdict = gate_set::verdict(&asked, &against.recall, &error, &regressed, attempts, set.budget);
        let record =
            train_ladder::record(made.version, &against, &verdict, &measured, set.budget, attempts, (self.now)());
        let measured = NetVersion {
            gate_set: set.print.clone(),
            recall: Map(measured.recall),
            value_error: Map(measured.value_error),
            ..made.clone()
        };
        let next = ladder.judged(&measured, record.clone(), &verdict);
        self.keep(LADDER, next.encode());
        self.put_away(st, record)
    }

    /// The round of a network that has been judged is over.
    fn put_away(&self, st: &TrainState, record: GateRecord) -> Outcome {
        let how =
            if record.promote { "passed the gate and is in use." } else { "did not pass the gate: it stays a file." };
        let words = format!("Network {} {how} {}", record.candidate, record.why);
        let end = TrainState { phase: IDLE.to_string(), said: words.clone(), ..st.clone() };
        self.save(&mut end.noted(LOOP, &words, (self.now)()));
        // Only the newest round's checkpoint is kept: a judged round is never gone on with.
        for round in self.store.list(ROUNDS).into_iter().filter(|r| *r != st.round.to_string()) {
            self.store.delete(&format!("{ROUNDS}/{round}"));
        }
        Outcome { kind: Kind::Judged, words, gate: Some(record) }
    }

    /// What a candidate is judged against: the network in use, by the numbers kept of it when they are this set's; none when
    /// stopped.
    #[allow(clippy::too_many_arguments)]
    fn against(
        &self,
        ladder: &TrainLadder,
        candidate: &Rc<dyn PriorNet>,
        run: &Run,
        set: &GateSet,
        gate: &GateRun<'_>,
        judged: &[String],
        stop: &Stop,
    ) -> Option<Against> {
        let bare = Against {
            version: 0,
            recall: set.bare(),
            error: gate.mean_error(candidate.heads(), candidate.head_mean()),
        };
        let runs = |v: &&NetVersion| v.vocab_hash == run.vocab.hash() && v.heads == run.heads;
        let Some(v) = ladder.by_version(ladder.in_use).filter(|_| ladder.in_use > 0).filter(runs) else {
            return Some(bare);
        };
        let same_hands = v.recall.0.len() == bare.recall.len()
            && bare.recall.iter().all(|(k, _)| v.recall.0.iter().any(|(held, _)| held == k));
        let every_head = judged.iter().all(|h| v.value_error.0.iter().any(|(held, _)| held == h));
        if v.gate_set == set.print && same_hands && every_head {
            let error = among(&v.value_error.0, judged);
            return Some(Against { version: v.version, recall: v.recall.0.clone(), error });
        }
        let Ok(net) = self.loader.load(&self.store.path(&v.file), v.version) else { return Some(bare) };
        let out = if net_prior::refusal(&*net, &run.vocab.hash(), &run.heads).is_some() {
            Some(bare)
        } else {
            gate.measure(&net, self.copies(v).as_ref(), stop, &mut || {}).map(|m| Against {
                version: v.version,
                error: among(&m.value_error, judged),
                recall: m.recall,
            })
        };
        net.close();
        out
    }

    /// What makes a network of the ladder again for each worker.
    fn copies(&self, v: &NetVersion) -> Option<Copies> {
        self.loader.copies(&self.store.path(&v.file), v.version)
    }

    /// The network in use for this run's maps, and what is said of it: why not, where it cannot be.
    fn in_use(&self, ladder: &TrainLadder, run: &Run) -> (Option<InUse>, Option<String>) {
        let Some(v) = ladder.by_version(ladder.in_use).filter(|_| ladder.in_use > 0) else { return (None, None) };
        let bare = |why: &str| (None, Some(format!("Mapped in the hand-written order: {why}")));
        let net = match self.loader.load(&self.store.path(&v.file), v.version) {
            Ok(net) => net,
            Err(why) => return bare(why.as_deref().unwrap_or("null")),
        };
        if let Some(why) = net_prior::refusal(&*net, &run.vocab.hash(), &run.heads) {
            net.close();
            return bare(&why);
        }
        (Some((net, self.copies(v))), Some(format!("Network {} ordered three in four maps", v.version)))
    }

    /// The round's hands mapped, half a side, the gate's left out; none when stopped: a round's maps are made whole or not at
    /// all.
    fn map_round(
        &self,
        round: i32,
        held: &HeldOut,
        in_use: Option<&InUse>,
        run: &Run,
        stop: &Stop,
    ) -> Option<Vec<String>> {
        let seed = round_seed(round);
        let half = self.sizes.hands / 2;
        let side = |first: bool, hands: i32| {
            gate_set::planned(self.deck, self.kit, first, hands, seed, self.sizes.budget).deals
        };
        let mut deals = side(true, self.sizes.hands - half);
        deals.extend(side(false, half));
        deals.retain(|d| !held.holds(d));
        let plan = gate_set::planned(self.deck, self.kit, true, 1, seed, self.sizes.budget).maps;
        let name = in_use.map(|(net, _)| net_prior::fingerprint(&**net));
        let prior = in_use.map_or_else(map_search::none, |(net, _)| gate_set::order(net.clone(), run.vocab.clone()));
        let plan = MapPlan { prior, ..plan };
        let copies = in_use.and_then(|(_, copies)| copies.as_ref());
        let crew = self.crew.ordered_by(gate_set::own(copies, &run.vocab));
        self.tell(MAPPING, 0, deals.len(), "");
        let (most, vocab, heads) = (self.sizes.records_per_map, &*run.vocab, &run.heads);
        let one = |plan: &MapPlan<'_>, i: usize, halt: &Stop| {
            let (order, name) = match &name {
                Some(name) if !i.is_multiple_of(NO_PRIOR_EVERY) => (plan.prior.clone(), name.as_str()),
                _ => (map_search::none(), "none"),
            };
            let m = gate_set::mapped(plan, &deals[i], order, Some(most), halt);
            training_export::records(&deals[i], &m, vocab, heads, name, most)
        };
        let mut told = |mapped: usize| self.tell(MAPPING, i32::try_from(mapped).unwrap_or(i32::MAX), deals.len(), "");
        let out = map_work::each(&plan, &crew, deals.len(), stop, &one, &mut told);
        if stop() {
            return None;
        }
        let out = out.into_iter().collect::<Option<Vec<_>>>()?;
        Some(out.into_iter().flatten().take(self.sizes.records_per_round).collect())
    }

    fn write_if_changed(&self, rel: &str, text: &str) {
        if self.store.read(rel).as_deref() != Some(text) {
            self.store.write(rel, text);
        }
    }
}

/// The errors of these heads.
fn among(of: &[(String, f64)], heads: &[String]) -> Vec<(String, f64)> {
    of.iter().filter(|(h, _)| heads.contains(h)).cloned().collect()
}

fn unreadable(rel: &str) -> Outcome {
    Outcome::new(
        Kind::Failed,
        format!(
            "{rel} was written by a newer version and could not be read: nothing is written over it. Update the app to train this deck."
        ),
    )
}

/// Every head a board has is one a run may train.
const _: () = assert!(BOARD_HEADS.len() == 9);
