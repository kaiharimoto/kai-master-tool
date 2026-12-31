//! Gameplay Mapper's training, Ai's hands (`AiTrain.kt`): the run read, begun, paused and tuned inside its bounds, the gate, and
//! the held-out hands in aggregate. Everything is the Training tab's own, and stands in the run's log as Ai's. Ai never turns the
//! trainer on, never sets the person's plan, never puts a network in use, which the gate does, and never reads a held-out hand.

use std::fmt::Write as _;
use std::task::Poll;

use neue_core::ai::{tool_spec, train_tools};
use neue_core::duel::effects::goldfish::words::count;
use neue_core::duel::mapper::train::gate_set::GateSet;
use neue_core::duel::mapper::train::train_ladder::TrainLadder;
use neue_core::duel::mapper::train::train_loop::{self, AI, IDLE, TrainState};
use neue_core::duel::mapper::train::{train_words, trainer_link};
use neue_core::json::Object;
use neue_core::kotlin;

use super::learn::away;
use super::mapper::id_of;
use super::{Answer, Desk, Group, Reply};
use crate::effects::Effects;
use crate::mapper::Mappers;
use crate::mapper::training::{self, Training, WHY};
use crate::shell::App;

/// The training's tools.
pub(super) struct TrainingTools;

type Go = Result<Reply, String>;

impl Group for TrainingTools {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        let app = &mut *desk.app;
        Some(go(match name {
            "train_status" => status(app, i),
            "train_start" => start(app, i),
            "train_pause" => pause(app),
            "train_tune" => tune(app, i),
            "train_gate" => gate(app, i),
            "eval_heldout" => held_out(app, i),
            _ => return None,
        }))
    }
}

fn go(came: Go) -> Reply {
    came.unwrap_or_else(|why| Answer::fail(why).into())
}

fn trainer<R>(app: &mut App, does: impl FnOnce(&mut Training, &mut App) -> R) -> R {
    app.with(does)
}

/// `then`, once `ready` says so.
fn once(ready: impl Fn(&mut App) -> bool + 'static, then: impl FnOnce(&mut App) -> Go + 'static) -> Reply {
    let mut then = Some(then);
    Reply::Waits(Box::new(move |app| {
        if !ready(app) {
            return Poll::Pending;
        }
        then.take().map_or(Poll::Pending, |then| Poll::Ready(go(then(app))))
    }))
}

/// The written effects read, so that a round maps what plays.
fn effects_read(app: &mut App) -> bool {
    app.with(|e: &mut Effects, _| e.loaded || e.problem.is_some())
}

/// A deck's training read from its files on a thread; an app with no folder keeps none.
fn read(
    app: &App,
    id: String,
    then: impl FnOnce(&mut App, (TrainState, TrainLadder, Option<GateSet>)) -> Go + 'static,
) -> Reply {
    let root = app.folder.clone();
    let read = move |_: &crate::work::Asked| match root {
        Some(root) => training::kept(&root, &id),
        None => (TrainState::new(&id), TrainLadder::new(&id), None),
    };
    away(app, "a deck's training", read, move |app, kept| go(then(app, kept)))
}

// ---- reading it --------------------------------------------------------------------------------------------------------

fn status(app: &mut App, i: &Object) -> Go {
    if !training::possible(app) {
        return Ok(Answer::ok(WHY, "Not on this device").into());
    }
    let none = "Save the deck first: a deck's network is trained on its cards and kept with it.";
    let id = id_of(app, i).ok_or(none)?;
    let sides = app.with(|m: &mut Mappers, _| m.reader(&id));
    let open = app.builder.deck_id.as_ref() == Some(&id);
    Ok(read(app, id, move |app, kept| {
        let boards = move |_: &crate::work::Asked| sides().0.map(|side| side.library.boards.len());
        Ok(away(app, "the Mapper's files", boards, move |app, boards| {
            let said = trainer(app, |t, app| described(t, app, &kept, open, boards));
            Answer::ok(said, "Read the training").into()
        }))
    }))
}

/// Where a deck's training stands, in words; its boards going second and first.
fn described(
    t: &Training,
    app: &App,
    (st, ladder, set): &(TrainState, TrainLadder, Option<GateSet>),
    open: bool,
    [second, first]: [usize; 2],
) -> String {
    let prefs = &app.settings().mapper_train;
    let running = open && t.running();
    let switch = if prefs.on { "on" } else { "off \u{2014} only the person switches it on, in the Training tab" };
    let python = t.python.as_ref().map_or("not found yet", |p| &p.version);
    let mut out = format!("The trainer: {switch}.\nPython: {python}");
    if let Some(missing) = &t.missing {
        let has = if missing.is_empty() {
            "torch, numpy, onnx and onnxruntime found".to_string()
        } else {
            train_words::missing(missing)
        };
        let _ = write!(out, "; {has}");
    }
    if let Some(said) = &t.check_said {
        let _ = write!(out, " ({said})");
    }
    let probe = prefs.probe.as_ref().map_or_else(|| "not probed yet".to_string(), train_words::probe);
    let _ = write!(out, ".\nThis machine: {probe}.\nThe plan: {}\n", train_words::plan(&Training::plan(app)));
    out += "\nThe run: ";
    if st.round == 0 {
        out += "no round yet.";
    } else {
        let phase = kotlin::lowercase(train_loop::words(&st.phase));
        let how = if running {
            " (running now)"
        } else if st.phase != IDLE {
            " (paused: train_start carries it on)"
        } else {
            ""
        };
        let _ = write!(out, "round {}, {phase}{how}.", st.round);
        if st.records > 0 {
            let _ = write!(out, " {} records this round.", count(st.records));
        }
    }
    if !kotlin::is_blank(&st.said) {
        let _ = write!(out, " Last: {}", st.said);
    }
    if let Some(p) = t.progress.as_ref().filter(|_| running) {
        let far = if p.total > 0 { format!(" {} of {}", p.done, p.total) } else { String::new() };
        let _ = write!(out, "\nNow: {}{far} {}", train_loop::words(p.phase), p.words);
    }
    if open {
        let _ = write!(out, "\nThe round's curves: {}", train_words::curves(&t.curves));
    }
    let _ = write!(out, "\n\nThe ladder:\n{}", train_words::ladder(ladder));
    if let Some(gate) = ladder.last_gate() {
        let _ = write!(out, "\n\nThe last gate: {}", train_words::gate(gate));
    }
    let _ = write!(
        out,
        "\n\nWhat train_tune may set (now): {}. Bounds: {} The batch, tier, workers and minutes are the plan's.",
        st.config.bounded().json(),
        trainer_link::LIMITS
    );
    if !st.log.is_empty() {
        out += "\n\nThe run's log, newest last:";
        for n in &st.log[st.log.len().saturating_sub(LOG_SHOWN)..] {
            let _ = write!(out, "\n- {}: {}", n.by, n.what);
        }
    }
    let _ = write!(out, "\n\nThe library: {first} boards going first, {second} going second.");
    if let Some(set) = set {
        let _ = write!(
            out,
            " Held out: {} hands at {} engine moves (eval_heldout for what they say).",
            set.hands.len(),
            set.budget
        );
    }
    out
}

/// Lines of the run's log shown.
const LOG_SHOWN: usize = 6;

fn held_out(app: &mut App, i: &Object) -> Go {
    let id = id_of(app, i).ok_or("Save the deck first.")?;
    Ok(read(app, id, |_, (_, ladder, set)| {
        let said = train_words::held_out(&ladder, set.as_ref());
        Ok(Answer::ok(said, "Read the held-out hands in aggregate").into())
    }))
}

// ---- running it --------------------------------------------------------------------------------------------------------

/// Why a call is not about the builder's deck.
fn elsewhere(app: &App, i: &Object) -> bool {
    id_of(app, i).is_some_and(|id| app.builder.deck_id.as_ref() != Some(&id))
}

fn start(app: &mut App, i: &Object) -> Go {
    if elsewhere(app, i) {
        return Err("Training runs on the builder's deck: open that deck first.".into());
    }
    if !app.settings().mapper_train.on {
        return Err(trainer(app, |t, app| t.refusal(app)).unwrap_or_else(|| "The trainer is off.".into()));
    }
    // A Python looked for first, when it has not been this run.
    trainer(app, |t, app| {
        if t.python.is_none() || t.missing.is_none() {
            t.check(app, app.settings().mapper_train.probe.is_none());
        }
    });
    let ready = |app: &mut App| effects_read(app) && trainer(app, |t, _| t.checking.is_none());
    Ok(once(ready, |app| {
        trainer(app, |t, app| t.start(app, AI))?;
        let name = &app.builder.named();
        let name = if kotlin::is_blank(name) { "the deck" } else { name };
        let round = app.held::<Training>().map_or(0, |t| t.state.round);
        let last = if round > 0 { format!(" (round {round} was last).") } else { ".".into() };
        let plan = train_words::plan(&Training::plan(app));
        Ok(Answer::ok(
            format!("Started (or carried on) a round on {name}: it maps hands, trains with {plan} exports the network and puts it through the gate. It runs in the background on page 10's Training tab; train_status follows it{last}"),
            "Started a training round",
        )
        .into())
    }))
}

fn pause(app: &mut App) -> Go {
    trainer(app, |t, _| {
        if !t.running() {
            return Err("No round is running.".to_string());
        }
        t.pause(AI);
        Ok(Answer::ok(
            "Pausing: the round stops at its next step (while training, the trainer saves its checkpoint first). train_start carries it on.",
            "Paused the training",
        )
        .into())
    })
}

fn tune(app: &mut App, i: &Object) -> Go {
    let id = app.builder.deck_id.clone().ok_or("Save the deck first.")?;
    if trainer(app, |t, _| t.running()) {
        return Err(
            "A round is running: its settings are tuned between rounds (train_pause first, or wait for it).".into()
        );
    }
    let i = i.clone();
    let of = id.clone();
    Ok(read(app, id, move |app, (state, _, _)| {
        if app.builder.deck_id.as_ref() != Some(&of) {
            return Err("Another deck was opened meanwhile, so nothing was changed. Ask again.".into());
        }
        let (config, problems) = train_tools::tuned(&state.config, &i);
        let why = tool_spec::string(&i, "why").unwrap_or_default();
        let set = trainer(app, |t, app| t.tune(app, &config, AI, why))?;
        let set = set.ok_or("The run's state could not be read: nothing was changed.")?;
        let problems = problems.iter().fold(String::new(), |all, p| all + " " + p);
        let limits = trainer_link::LIMITS;
        Ok(Answer::ok(
            format!("The next round trains with {} (each held inside {limits}). The batch and minutes stay the plan's.{problems}", set.json()),
            "Tuned the training",
        )
        .into())
    }))
}

fn gate(app: &mut App, i: &Object) -> Go {
    if elsewhere(app, i) {
        return Err("The gate runs on the builder's deck: open that deck first.".into());
    }
    // Its files are read first: which network waits is there (B440). And a Python is looked for as for a round, where the person
    // has the trainer on.
    trainer(app, |t, app| {
        t.open(app, false);
        if app.settings().mapper_train.on && t.python.is_none() {
            t.check(app, false);
        }
    });
    let ready = |app: &mut App| effects_read(app) && trainer(app, |t, _| !t.reading() && t.checking.is_none());
    Ok(once(ready, |app| {
        let gates = trainer(app, |t, _| t.ladder.gates.len());
        trainer(app, |t, app| t.gate(app, AI))?;
        Ok(once(
            |app| trainer(app, |t, _| !t.running() && !t.reading()),
            move |app| {
                // One paused or broken off leaves no verdict, and an earlier network's is not its own (B441).
                trainer(app, |t, _| match t.ladder.last_gate().filter(|_| t.ladder.gates.len() > gates) {
                    Some(last) => {
                        let did = if last.promote { "passed the gate" } else { "did not pass" };
                        Ok(Answer::ok(train_words::gate(last), format!("Network {} {did}", last.candidate)).into())
                    }
                    None => Err(t.said.clone().unwrap_or_else(|| "The gate kept nothing.".into())),
                })
            },
        ))
    }))
}
