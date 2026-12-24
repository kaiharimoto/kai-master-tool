//! The Training tab (`TrainingTab.kt`, M.md §4.4 and §6½), the desk's alone: the person's switch, their Python and the plan;
//! what the round is doing, its curves and the gate's last verdict; and every network made, by its rating.

use neue_core::duel::effects::goldfish::words::count;
use neue_core::duel::mapper::train::train_gate::BASE;
use neue_core::duel::mapper::train::train_ladder::GateRecord;
use neue_core::duel::mapper::train::train_loop::{self, AI, GATE_BUILD, GATING, IDLE, PERSON, Progress};
use neue_core::duel::mapper::train::train_words;
use neue_core::duel::mapper::train::trainer_link::{TrainCurves, TrainEvent};
use neue_core::kotlin;
use neue_core::stored::generated::{HardwarePlan, ModelTier};
use neue_kit::layout::{Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::{BODY, SIDE_BODY, SUITE_BODY, Sheet, charts};
use crate::cursor;
use crate::mapper::training::{Training, WHY};
use crate::pages::sheet::{PLAIN, PRIMARY};
use crate::parts;
use crate::shell::App;

/// Every press of the tab.
pub(super) const TRAINING: &str = "mapper:train:";
const ON: &str = "mapper:train:on";
const OFF: &str = "mapper:train:off";
const FIND: &str = "mapper:train:find";
const PROBE: &str = "mapper:train:probe";
const TIER: &str = "mapper:train:tier:";
const BATCH: &str = "mapper:train:batch:";
const START: &str = "mapper:train:start";
const JUDGE: &str = "mapper:train:judge";
const PAUSE: &str = "mapper:train:pause";
const NETWORK: &str = "mapper:train:network:";
/// The Python's path, as typed.
pub(super) const PYTHON_FIELD: &str = "mapper:in:python";

/// The batches a plan of the person's own may have.
const BATCHES: [i32; 4] = [32, 64, 128, 256];
/// How many of the log's lines are on show.
const LOG: usize = 8;

fn held(app: &App) -> Option<&Training> {
    app.held::<Training>()
}

/// `trainingSubtitle(h)`: the deck, the network in use, and the step.
pub(super) fn subtitle(app: &App) -> String {
    let name = Some(app.builder.name.as_str()).filter(|name| !kotlin::is_blank(name)).unwrap_or("No deck");
    let Some(t) = held(app) else { return name.to_string() };
    let order = match t.ladder.in_use {
        0 => "the hand-written order in use".to_string(),
        v => format!("network {v} in use"),
    };
    let step = if t.running() {
        format!(" \u{b7} {}", train_loop::words(t.progress.as_ref().map_or(&*t.state.phase, |p| p.phase)))
    } else if t.state.phase == IDLE {
        String::new()
    } else {
        format!(" \u{b7} {}, paused", train_loop::words(&t.state.phase))
    };
    format!("{name} \u{b7} {order}{step}")
}

/// `stepVersion(h, by)`: the ladder's row above or below the one that is open.
pub(super) fn step(app: &mut App, by: isize) {
    app.with(|t: &mut Training, _| {
        let mut all: Vec<i32> = t.ladder.versions.iter().map(|v| v.version).collect();
        all.sort_unstable();
        all.insert(0, 0);
        let at = all.iter().position(|v| *v == t.chosen.unwrap_or(0)).unwrap_or(0);
        t.chosen = Some(all[at.saturating_add_signed(by).min(all.len() - 1)]).filter(|v| *v > 0);
    });
}

/// `(x * 1000).roundToInt() / 1000.0`, a line for no number.
fn three(x: f64) -> String {
    let whole = (x * 1000.0 + 0.5).floor().clamp(f64::from(i32::MIN), f64::from(i32::MAX));
    if x.is_finite() { kotlin::double_to_string(whole / 1000.0) } else { "\u{2014}".to_string() }
}

/// `x.roundToInt()`.
fn round(x: f64) -> i32 {
    crate::pages::sheet::whole((x + 0.5).floor())
}

fn signed(x: f64) -> String {
    let sign = if x >= 0.0 { "+" } else { "\u{2212}" };
    if x.is_finite() { format!("{sign}{}", round(x.abs())) } else { "\u{2014}".to_string() }
}

fn chance(x: f64) -> String {
    if x < 0.001 { "< 0.001".to_string() } else { three(x) }
}

/// What the Python's path is typed as, or was.
pub(super) fn path(app: &App) -> String {
    let typed = held(app).and_then(|t| t.typing.clone());
    typed.unwrap_or_else(|| app.settings().mapper_train.python.clone())
}

pub(super) fn type_path(app: &mut App, said: &str) {
    app.with(|t: &mut Training, _| t.typing = Some(said.to_string()));
}

/// The path as it is typed, looked for a Python at.
pub(super) fn find(app: &mut App) {
    let path = path(app);
    app.with(|t: &mut Training, app| {
        t.set_python(app, &path);
        t.check(app, true);
    });
}

/// The open deck's training read, and a Python looked for where the switch is on. Whether anything drawn changed.
pub(super) fn follow(app: &mut App, came: bool) -> bool {
    app.with(|t: &mut Training, app| {
        let read = t.open(app, came);
        if came {
            t.opened();
        }
        t.look_once(app) || read
    })
}

/// The round paused, by the keys that stop a run. Whether one was running.
pub(super) fn pause(app: &mut App) -> bool {
    app.with(|t: &mut Training, _| {
        let running = t.running();
        t.pause(PERSON);
        running
    })
}

/// The newest network's verdict opened, or the one that is put away.
pub(super) fn turn(app: &mut App) {
    app.with(|t: &mut Training, _| {
        t.chosen = if t.chosen.is_some() { None } else { t.ladder.versions.iter().map(|v| v.version).max() };
    });
}

/// The verdict that is open.
pub(super) fn chosen(app: &App) -> bool {
    held(app).is_some_and(|t| t.chosen.is_some())
}

/// What a press on the tab does. Whether it was one of its.
pub(super) fn chose(app: &mut App, name: &str) -> bool {
    let at = |prefix: &str| name.strip_prefix(prefix).and_then(|at| at.parse::<usize>().ok());
    match name {
        ON | OFF => app.with(|t: &mut Training, app| t.switch(app, name == ON)),
        FIND => find(app),
        PROBE => app.with(|t: &mut Training, app| {
            t.check(app, true);
        }),
        START | JUDGE => app.with(|t: &mut Training, app| {
            let begun = if name == START { t.start(app, PERSON) } else { t.gate(app, PERSON) };
            if let Err(why) = begun {
                t.said = Some(why);
            }
        }),
        PAUSE => app.with(|t: &mut Training, _| t.pause(PERSON)),
        _ => {
            let plan = |app: &App| app.settings().mapper_train.plan.clone().unwrap_or_else(|| Training::plan(app));
            // `setPlan`: the person's own, which no probe replaces.
            let own = |plan: HardwarePlan| HardwarePlan { personal: true, why: "Yours.".to_string(), ..plan };
            if let Some(i) = at(TIER) {
                let tier = i.checked_sub(1).and_then(|i| ModelTier::ENTRIES.get(i)).copied();
                let plan = tier.map(|tier| own(HardwarePlan { tier, ..plan(app) }));
                app.update_settings(|s| s.mapper_train.plan = plan);
            } else if let Some(batch) = at(BATCH).and_then(|i| BATCHES.get(i)).copied() {
                let plan = own(HardwarePlan { batch, ..plan(app) });
                app.update_settings(|s| s.mapper_train.plan = Some(plan));
            } else if let Some(version) = at(NETWORK).and_then(|v| i32::try_from(v).ok()).filter(|v| *v > 0) {
                app.with(|t: &mut Training, _| t.chosen = Some(version).filter(|v| t.chosen != Some(*v)));
            } else {
                return name == format!("{NETWORK}0");
            }
        }
    }
    true
}

/// A label of its own width, and what stands beside it.
fn named(sheet: &Sheet<'_>, what: &str, wide: f32, gap: f32, words: Node) -> Node {
    let what = sheet.kit.nu_text(
        what,
        neue_kit::kit::Role::Label,
        sheet.kit.colors.quiet,
        Some(2),
        skia_safe::textlayout::TextAlign::Left,
    );
    let what = what.outside(vec![Modifier::Width(sheet.px(wide))]);
    Node::row(sheet.px(gap), Bias::START, vec![what, words]).with(Modifier::FillMaxWidth)
}

impl Sheet<'_> {
    /// `TrainingTab`.
    pub fn training_tab(&self) -> Node {
        let trainer = held(self.app).filter(|_| crate::mapper::training::possible(self.app));
        let Some(t) = trainer else {
            return parts::empty(self.kit, "Training is the desk's.", WHY, None);
        };
        let pane = |parts: Vec<Node>, gap: f32, pad: f32, name: &str| {
            let pad = self.px(pad);
            let inside = self.column(gap, parts).outside(vec![Modifier::Padding(pad, pad, pad, pad)]);
            self.scrolled(inside, name)
        };
        let side = |node: Node| node.outside(vec![Modifier::Width(self.px(320.0))]);
        let panes = vec![
            side(pane(self.trainer(t), 12.0, 20.0, SUITE_BODY)),
            pane(self.round_now(t), 16.0, 24.0, BODY).weighted(1.0, true),
            side(pane(self.networks(t), 10.0, 20.0, SIDE_BODY)),
        ];
        Node::row(self.px(tokens().grid.gutter as f32), Bias::START, panes).with(Modifier::FillMaxSize)
    }

    /// Half a line of paper, where a rule stood.
    fn half(&self) -> Node {
        self.gap(tokens().grid.line as f32 / 2.0)
    }

    /// `Helper`: the switch, the Python, the machine and the plan.
    fn trainer(&self, t: &Training) -> Vec<Node> {
        let prefs = &self.app.settings().mapper_train;
        let ways = [(true, "On", ON, "Turn on"), (false, "Off", OFF, "Turn off")].map(|(state, word, name, does)| {
            let chosen = state == prefs.on;
            let turn = Press::new(name);
            self.kit.chosen_word(word, chosen, chosen).pressing(if chosen { turn } else { turn.caption(does) })
        });
        let toggle = Node::row(0, Bias::CENTER, ways.into())
            .with(Modifier::HeightIn(self.kit.line(), INFINITY))
            .outside(vec![Modifier::Describes("Train on this computer".to_string())]);
        let ai = "It runs your own Python with torch, as a program of its own: off until you switch it on. Ai can never \
                  switch it on, change your plan, or promote a network the gate failed.";
        let field = self.dense(PYTHON_FIELD, &path(self.app), "python3 on the PATH").weighted(1.0, true);
        let looking = t.checking.is_some().then_some("Looking already");
        let mut parts = vec![
            self.label("The trainer"),
            self.line(10.0, vec![self.words("Train on this computer").weighted(1.0, true), toggle]),
            self.quiet(ai),
            self.half(),
            self.label("Python"),
            self.line(6.0, vec![field, self.unless("Find", PLAIN, FIND, looking)]),
        ];
        if let Some(checking) = &t.checking {
            parts.push(self.kit.working(checking, None));
        } else if let Some(python) = &t.python {
            parts.push(self.words(&python.version));
            parts.extend(t.missing.as_ref().map(|missing| {
                self.words(&if missing.is_empty() {
                    "torch, numpy, onnx and onnxruntime found.".to_string()
                } else {
                    train_words::missing(missing)
                })
            }));
        } else {
            parts.push(self.quiet(if prefs.on { "Not looked for yet." } else { "Switch it on to look for Python." }));
        }
        parts.extend(t.check_said.as_ref().map(|said| self.words(said)));
        let ready = prefs.on && t.checking.is_none() && t.missing.as_ref().is_some_and(Vec::is_empty);
        let off = (!ready).then_some("Switch it on, with torch found");
        parts.extend([
            self.half(),
            self.label("This machine"),
            self.words(&prefs.probe.as_ref().map_or_else(|| "Not probed yet.".to_string(), train_words::probe)),
            self.flush(self.unless("Probe again", PLAIN, PROBE, off)),
            self.label("The plan"),
            // A round maps on one thread here, however many the plan names.
            self.words(&train_words::plan(&HardwarePlan { workers: 1, ..Training::plan(self.app) })),
            self.words("Yours, if you set it: a new probe never replaces it, and Ai never changes it."),
        ]);
        let mine = prefs.plan.as_ref();
        let mut tiers = vec!["The probe's"];
        tiers.extend(ModelTier::ENTRIES.iter().map(|tier| tier.serial_name()));
        let at = mine.map_or(0, |p| ModelTier::ENTRIES.iter().position(|tier| *tier == p.tier).map_or(0, |i| i + 1));
        parts.push(self.flush(self.choice_row(Some(at), &tiers, TIER)));
        if let Some(mine) = mine {
            let words = BATCHES.map(|b| format!("Batch {b}"));
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            let at = BATCHES.iter().position(|b| *b == mine.batch);
            parts.push(self.flush(self.choice_row(at, &words, BATCH)));
        }
        parts
    }

    /// `Now`: the round's step and its buttons, its curves, the last verdict and the run's log.
    fn round_now(&self, t: &Training) -> Vec<Node> {
        if self.app.builder.deck_id.is_none() {
            let why = "Save the deck first: its network is trained on its own cards, and kept with it.";
            return vec![parts::empty(self.kit, "Nothing to train yet.", why, None)];
        }
        let (st, running) = (&t.state, t.running());
        let phase = t.progress.as_ref().filter(|_| running).map_or(st.phase.as_str(), |p| p.phase);
        // What was read before a round began still stands at the last one.
        let round = if running && st.phase == IDLE { st.round.wrapping_add(1) } else { st.round };
        let title = if round == 0 {
            "No round yet".to_string()
        } else {
            format!("Round {round}: {}", kotlin::lowercase(train_loop::words(phase)))
        };
        let mut row = Vec::new();
        if running {
            row.push(self.unless("Pause", PRIMARY, PAUSE, t.pausing().then_some("Pausing")));
        } else {
            if st.phase == GATING {
                row.push(self.act("Judge the candidate", PLAIN, JUDGE));
            }
            let words = if st.phase == IDLE { "Start a round" } else { "Resume the round" };
            row.push(self.unless(words, PRIMARY, START, t.refusal(self.app).as_deref()));
        }
        let mut parts = vec![self.title(&title, 2), self.flush(self.row(8.0, row))];
        if let Some(p) = t.progress.as_ref().filter(|_| running) {
            parts.push(self.words(&far(p)));
        }
        if let Some(name) = t.unread() {
            parts.push(self.medium(
                &format!("{name} could not be read. It is left as it is, and nothing is written over it."),
                None,
            ));
        }
        let said = t.said.as_ref().or(Some(&st.said).filter(|said| !kotlin::is_blank(said) && !running));
        parts.extend(said.map(|said| self.words(said)));
        parts.extend([self.half(), self.label("This round's curves"), self.curves(&t.curves)]);
        parts.push(self.words(&train_words::curves(&t.curves)));
        parts.extend([self.half(), self.label("The gate")]);
        parts.push(match t.ladder.last_gate() {
            Some(gate) => self.judged(gate),
            None => self.words(
                "A new network replaces the one in use only when it finds the boards nothing beats sooner, on held-out \
                 hands no round trains on, predicts each trait no worse, and still finds every board you confirmed. Each \
                 round ends there.",
            ),
        });
        if !st.log.is_empty() {
            parts.extend([self.half(), self.label("The run's log")]);
            parts.extend(st.log.iter().rev().take(LOG).map(|note| {
                let by = match note.by.as_str() {
                    AI => &self.app.settings().ai.name,
                    PERSON => "You",
                    _ => "Loop",
                };
                named(self, by, 48.0, 8.0, self.lines(&note.what, false, 2))
            }));
        }
        parts
    }

    /// `Curves`: the training loss as a line, the held-out objective as squares on it, over the steps.
    fn curves(&self, curves: &TrainCurves) -> Node {
        let steps: Vec<(i32, f64)> =
            curves.steps.iter().map(|s| (s.step, s.loss)).filter(|s| s.1.is_finite()).collect();
        let evals: Vec<(i32, f64)> =
            curves.evals.iter().map(|e| (e.step, e.objective)).filter(|e| e.1.is_finite()).collect();
        if steps.is_empty() && evals.is_empty() {
            let words = self.quiet("The curves draw as the trainer reports.");
            return Node::stack((Bias::CENTER, Bias::CENTER), vec![words])
                .outside(vec![Modifier::FillMaxWidth, Modifier::Height(self.px(140.0))]);
        }
        let last = steps.iter().chain(&evals).map(|s| s.0).max().unwrap_or(0).max(1);
        let pad = self.px(8.0);
        let chart = Node::space().outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Height(self.px(160.0)),
            Modifier::Padding(pad, pad, pad, pad),
            Modifier::Draw(charts::training_curves(self.kit, steps, evals, last)),
            Modifier::FillMaxSize,
        ]);
        let ends =
            vec![self.faint("step 0"), Node::space().weighted(1.0, true), self.faint(&format!("step {}", count(last)))];
        let key = self.quiet("The line is the training loss; the squares, the held-out objective.");
        let ends = Node::row(0, Bias::START, ends).with(Modifier::FillMaxWidth);
        self.column(4.0, vec![key, chart, ends]).with(Modifier::FillMaxWidth)
    }

    /// `Verdict`: whether a network passed, why, and every number the gate read.
    fn judged(&self, g: &GateRecord) -> Node {
        let against = if g.against == 0 { "the hand-written order".into() } else { format!("network {}", g.against) };
        let passed = if g.promote { self.label("Passed") } else { self.faint("Not passed") };
        let head = self.words(&format!("Network {} against {against}", g.candidate));
        let mut parts = vec![self.row(10.0, vec![passed, head]), self.words(&g.why)];
        let mut rows = vec![
            ("Held-out hands", format!("{} at {} engine moves each", g.hands, count(g.budget))),
            ("More of the front", format!("{} hands", g.wins)),
            ("Less", format!("{} hands", g.losses)),
            ("As much", format!("{} hands", g.ties)),
            (
                "Sign test",
                format!(
                    "p {}, needed below {} ({} tried since the last promotion)",
                    chance(g.p),
                    chance(g.bar),
                    g.attempts
                ),
            ),
            ("Front recall", format!("{} against {}", three(g.recall), three(g.against_recall))),
            ("Search rating", format!("{} ({} to {})", signed(g.elo), signed(g.elo_low), signed(g.elo_high))),
        ];
        if !g.value_error.0.is_empty() {
            let of = |head: &str| g.against_error.0.iter().find(|(h, _)| h == head).map_or(f64::NAN, |(_, e)| *e);
            let each = g.value_error.0.iter().map(|(h, e)| format!("{h} {} against {}", three(*e), three(of(h))));
            rows.push(("Value error, by trait", each.collect::<Vec<_>>().join(" \u{b7} ")));
        }
        if g.regressed > 0 {
            rows.push(("Confirmed boards lost", g.regressed.to_string()));
        }
        parts.extend(
            rows.into_iter()
                .map(|(what, words)| named(self, what, 150.0, 10.0, self.words(&words).weighted(1.0, true))),
        );
        self.column(8.0, parts).with(Modifier::FillMaxWidth)
    }

    /// `Ladder`: the hand-written order at its rating, then every network, the newest first.
    fn networks(&self, t: &Training) -> Vec<Node> {
        let l = &t.ladder;
        let mut parts = vec![
            self.label("The ladder"),
            self.words(
                "Search ratings: how much sooner a network's maps find the boards nothing beats, never how well it plays.",
            ),
        ];
        let base = round(BASE).to_string();
        let standing = (l.in_use == 0).then_some(("In use", true));
        parts.push(self.network(t, 0, "The hand-written order", &base, "", standing));
        let mut versions: Vec<_> = l.versions.iter().collect();
        versions.sort_by_key(|v| std::cmp::Reverse(v.version));
        for v in versions {
            let rating = v.rated.as_ref().map_or("\u{2014}".to_string(), |r| round(r.elo).to_string());
            let range = v.rated.as_ref().map(|r| format!("{}\u{2013}{} \u{b7} ", round(r.low), round(r.high)));
            let tier = if kotlin::is_blank(&v.tier) { "?" } else { &v.tier };
            let detail = format!("{}tier {tier}, round {}", range.unwrap_or_default(), v.round);
            let standing = if v.version == l.in_use {
                Some(("In use", true))
            } else if v.rated.is_none() {
                Some(("Not judged yet", false))
            } else {
                (!v.promoted).then_some(("Failed the gate: kept as a file", false))
            };
            parts.push(self.network(t, v.version, &format!("Network {}", v.version), &rating, &detail, standing));
        }
        let gate = t.chosen.and_then(|v| l.gates.iter().rev().find(|g| g.candidate == v));
        parts.extend(gate.into_iter().flat_map(|gate| [self.half(), self.judged(gate)]));
        let held_out = train_words::held_out(l, t.gate_set.as_ref());
        let held_out = held_out.lines().next().unwrap_or_default();
        parts.extend([self.half(), self.label("Held out"), self.words(held_out)]);
        parts
    }

    /// `LadderRow`.
    fn network(
        &self,
        t: &Training,
        version: i32,
        name: &str,
        rating: &str,
        detail: &str,
        standing: Option<(&str, bool)>,
    ) -> Node {
        let chosen = version > 0 && t.chosen == Some(version);
        let named = if chosen { self.medium(name, None) } else { self.words(name) };
        let mut said = vec![self.line(0.0, vec![named, Node::space().weighted(1.0, true), self.words(rating)])];
        if !detail.is_empty() {
            said.push(self.quiet(detail));
        }
        said.extend(standing.map(|(words, medium)| if medium { self.medium(words, None) } else { self.words(words) }));
        let (gap, down) = (self.px(8.0), self.px(4.0));
        let mark = cursor::focus_mark(self.kit, chosen).outside(vec![Modifier::Padding(0, down, gap, 0)]);
        let press = Press::labelled(format!("{NETWORK}{version}"), format!("{name}, rated {rating}"));
        let press = if version == 0 { press } else { press.caption("Its verdict") };
        let row = Node::row(0, Bias::START, vec![mark, self.column(4.0, said).weighted(1.0, true)]);
        row.outside(vec![Modifier::FillMaxWidth, Modifier::Press(press), Modifier::Padding(0, gap, 0, gap)])
    }
}

/// `ProgressLine`: the step, how far it is, and what it says.
fn far(p: &Progress) -> String {
    let building = p.phase == GATE_BUILD;
    let mut out = if building { "Mapping the held-out hands" } else { train_loop::words(p.phase) }.to_string();
    if p.total > 0 {
        out.push_str(&format!(": {} of {}", count(p.done), count(p.total)));
    } else if p.done > 0 {
        out.push_str(&format!(": {} mapped", count(p.done)));
    } else if let Some(TrainEvent::Step(step)) = &p.event {
        out.push_str(&format!(": step {}, loss {}", count(step.step), three(step.loss)));
    }
    if !kotlin::is_blank(&p.words) && !building {
        out.push_str(&format!(" \u{b7} {}", p.words));
    }
    out
}
