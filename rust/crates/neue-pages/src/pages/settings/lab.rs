//! The harness lab's settings (`LabSettings.kt`): what it is doing, whether trials may run on this computer, its budget, and
//! the trials whose books wait for the person's pick. The budget is the person's alone: what is typed is kept here, as Enter
//! is pressed or the field let go of, and nowhere else.

use neue_core::ai::usage::dollars as typed_dollars;
use neue_core::kotlin;
use neue_core::stored::generated::LabPrefs;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;

use super::rows::{Sheet, Switch};
use crate::ai::lab::{self, Lab, cents, dollars, pick};
use crate::desk::{Input, Outcome};
use crate::lab::Labs;
use crate::parts::{self, Writing, Wrote, figures};
use crate::shell::{App, Field, Held};

/// Comparing a trial's books, by the trial's id.
const COMPARE: &str = "settings:lab:compare:";
/// Stopping the trial that runs.
const STOP: &str = "settings:lab:stop";
/// What each is, for who hears it: the words round them are lines of their own.
const NAMES: [&str; 5] =
    ["A run, millions of tokens", "A run, dollars", "A day, millions of tokens", "A day, dollars", "In all, dollars"];
/// The budget's fields: a run's and a day's tokens, in millions, and dollars, then the dollars of them all.
const FIELDS: [&str; 5] = [
    "settings:lab:run",
    "settings:lab:run-dollars",
    "settings:lab:day",
    "settings:lab:day-dollars",
    "settings:lab:all",
];
/// The most figures of each, none for a sum of money, which keeps what is typed ([`typed_dollars`]); and how wide it is, in dp.
const SIZES: [(Option<usize>, f32); 5] = [(Some(4), 64.0), (None, 72.0), (Some(5), 64.0), (None, 72.0), (None, 72.0)];

/// Whether trials may run here: the person's yes.
pub(super) const ALLOW: Switch = Switch {
    name: "settings:lab:allow:",
    read: |app| app.settings().lab.allowed,
    write: |app, on| set_budget(app, |lab| lab.allowed = on),
};

/// The budget as it is typed.
#[derive(Default)]
struct Typed {
    /// What each field says, and the budget it was read from.
    said: Option<([String; 5], [String; 5])>,
    writing: Option<Writing>,
}

impl Held for Typed {
    fn make(_: &App) -> Self {
        Typed::default()
    }
}

/// The budget as its fields say it.
fn kept(lab: &LabPrefs) -> [String; 5] {
    [
        (lab.run_tokens / 1_000_000).to_string(),
        dollars(lab.run_cents),
        (lab.day_tokens / 1_000_000).to_string(),
        dollars(lab.day_cents),
        dollars(lab.total_cents),
    ]
}

/// What each field says: what is typed, but for one whose budget has changed since.
fn said(app: &App) -> [String; 5] {
    let now = kept(&app.settings().lab);
    let Some((said, of)) = app.held::<Typed>().and_then(|typed| typed.said.clone()) else { return now };
    let mut out = now;
    for (i, now) in out.iter_mut().enumerate() {
        if *now == of[i] {
            now.clone_from(&said[i]);
        }
    }
    out
}

/// The lab's budget changed.
fn set_budget(app: &mut App, change: impl FnOnce(&mut LabPrefs)) {
    let mut lab = app.settings().lab.clone();
    change(&mut lab);
    if lab != app.settings().lab {
        Labs::set_budget(app, &lab);
    }
}

/// What is typed made the budget; what is no number leaves its part as it was.
fn keep(app: &mut App) {
    let said = said(app);
    let millions = |i: usize, was: &mut i64| {
        *was = kotlin::to_long_or_null(&said[i]).unwrap_or(*was / 1_000_000) * 1_000_000;
    };
    set_budget(app, |lab| {
        millions(0, &mut lab.run_tokens);
        millions(2, &mut lab.day_tokens);
        for (i, was) in [(1, &mut lab.run_cents), (3, &mut lab.day_cents), (4, &mut lab.total_cents)] {
            *was = cents(&said[i]).unwrap_or(*was);
        }
    });
}

/// Settings is opened: what the lab has spent and what waits are read again, and nothing is being typed.
pub(super) fn opened(app: &mut App) {
    app.with(|typed: &mut Typed, _| *typed = Typed::default());
    lab::reread(app);
}

/// Whether a field of the budget has the keys.
pub(super) fn typing(app: &App) -> bool {
    app.held::<Typed>().is_some_and(|typed| typed.writing.is_some())
}

/// What it says.
pub(super) fn field(app: &App) -> Option<&str> {
    app.held::<Typed>()?.writing.as_ref().map(|writing| writing.field.text())
}

/// What the field that has the keys is pressed by.
pub(super) fn written_in(app: &App) -> Option<&str> {
    app.held::<Typed>()?.writing.as_ref().map(|writing| writing.name.as_str())
}

/// What the window does to a field that has the keys, a choice or the caret moved, where it is one of these.
pub(super) fn edits(app: &mut App, change: &mut dyn FnMut(&mut Field)) -> bool {
    typing(app) && app.with(|typed: &mut Typed, _| parts::edits(&mut typed.writing, change))
}

/// The keys let go of the budget, which is kept. Whether it had them.
pub(super) fn lets_go(app: &mut App) -> bool {
    let had = typing(app) && app.with(|typed: &mut Typed, _| typed.writing.take()).is_some();
    if had {
        keep(app);
    }
    had
}

/// What is typed, while a field of the budget has the keys.
pub(super) fn takes(app: &mut App, input: &Input<'_>) -> Outcome {
    let (mut said, of) = (said(app), kept(&app.settings().lab));
    let wrote = app.with(|typed: &mut Typed, _| {
        let Some(writing) = &mut typed.writing else { return Wrote::Nothing };
        let wrote = writing.takes(input);
        if wrote == Wrote::Changed
            && let Some(i) = FIELDS.iter().position(|name| *name == writing.name)
        {
            let text = writing.field.text();
            said[i] = match SIZES[i].0 {
                Some(most) => figures(text, most),
                None => typed_dollars::kept(text).to_string(),
            };
            writing.kept(said[i].clone());
            typed.said = Some((said, of));
        }
        wrote
    });
    match wrote {
        Wrote::Nothing => return Outcome::default(),
        // Enter keeps it and leaves the keys where they are.
        Wrote::Done => {
            keep(app);
            // What was kept is said as it was understood: "2,50" is 2.50.
            let now = self::said(app);
            app.with(|typed: &mut Typed, _| {
                let Some(writing) = &mut typed.writing else { return };
                if let Some(i) = FIELDS.iter().position(|name| *name == writing.name) {
                    writing.kept(now[i].clone());
                }
            });
        }
        Wrote::Moved | Wrote::Changed => {}
    }
    Outcome::done()
}

/// What pressing `name` does, if it is one of these.
pub(super) fn chose(app: &mut App, name: &str) -> Option<Outcome> {
    if let Some(i) = FIELDS.iter().position(|field| *field == name) {
        let text = said(app)[i].clone();
        app.with(|typed: &mut Typed, _| typed.writing = Some(Writing::new(name, &text, false)));
        return Some(Outcome::done());
    }
    if name == STOP {
        app.with(|labs: &mut Labs, _| labs.stop());
        return Some(Outcome::done());
    }
    let id = name.strip_prefix(COMPARE)?;
    app.held::<Lab>()?.trial(id)?;
    pick::open(app, id);
    Some(Outcome::done())
}

fn line(kit: &Kit, parts: Vec<Node>) -> Node {
    Node::row(kit.px(8.0), Bias::CENTER, parts)
}

impl Sheet<'_> {
    /// The setting the index calls `label`, if it is one of these. Whether it is.
    pub(super) fn lab(&mut self, label: &str) -> bool {
        match label {
            "The harness lab" => {
                let help = "Trials of how Ai works: the same task done two ways on copies of a deck's guide, read side by side. \
                            Claude starts them through Claude at your desk; Ai never starts, reads or grades one. Your deck's own \
                            guide, book and notes are never written.";
                let labs = self.app.held::<Labs>();
                let running = labs.and_then(Labs::running);
                let does =
                    running.map_or("Nothing running".into(), |(trial, run)| format!("Running {trial}, run {run}"));
                let mut parts = vec![self.kit.words(&does, false, false)];
                let said = labs.map(Labs::said).unwrap_or_default();
                if !kotlin::is_blank(&said) {
                    parts.push(self.kit.words(&said, false, false));
                }
                if labs.is_some_and(Labs::runs) {
                    let stop = self.action(STOP, "Stop", ActionStyle::default(), None);
                    parts.push(stop.outside(vec![self.kit.flush_start()]));
                }
                self.row("The harness lab", help, None, Node::column(self.px(6.0), Bias::START, parts));
            }
            "Allow trials" => {
                let help = "Lets the lab run trials on this computer, within the budget below. Off, nothing runs, whoever asks.";
                let toggle = self.toggle(&ALLOW);
                self.row("Allow trials", help, Some(&ALLOW), toggle);
            }
            "Its budget" => self.budget(),
            _ => return false,
        }
        true
    }

    fn budget(&mut self) {
        let help = "The most one run, one day and all the trials together may spend: millions of tokens of every kind (cached ones \
                    count), and dollars at list price where the app knows the model's. A run is stopped at its budget; a day's \
                    and the total are checked before each run, a whole run at a time.";
        let (kit, app, said) = (self.kit, self.app, said(self.app));
        let writing = app.held::<Typed>().and_then(|typed| typed.writing.as_ref());
        let words = |said: &str| kit.words(said, false, false);
        let field = |i: usize| {
            let (said, caret) = parts::written(writing, FIELDS[i], &said[i]);
            let field = kit.dense_typed(said, "", caret);
            field.outside(vec![
                Modifier::Width(kit.px(SIZES[i].1)),
                Modifier::Press(Press::field(FIELDS[i]).told(NAMES[i])),
            ])
        };
        let day = app.held::<Lab>().map(|lab| &lab.day);
        let (tokens, today, all) = day.map_or((0, 0.0, 0.0), |day| (day.tokens, day.cents, day.all_cents));
        let millions = kotlin::double_to_string(tokens as f64 / 1_000_000.0);
        let today = format!("Spent today: {millions} M tokens, {} dollars", dollars(today as i32));
        let whole = dollars(app.settings().lab.total_cents);
        let all = format!("Spent in all: {} of {whole} dollars", dollars(all as i32));
        // What is no plain sum is not kept, and says so (B1195).
        let refused = [1, 3, 4].iter().find_map(|i| typed_dollars::refusal(&said[*i]));
        let mut parts = vec![
            line(kit, vec![words("A run"), field(0), words("M tokens, dollars"), field(1)]),
            line(kit, vec![words("A day"), field(2), words("M tokens, dollars"), field(3)]),
            line(kit, vec![words("In all, dollars"), field(4)]),
        ];
        parts.extend(refused.map(words));
        parts.extend([kit.label(&today, true), kit.label(&all, true)]);
        self.row("Its budget", help, None, Node::column(self.px(6.0), Bias::START, parts));
    }

    /// The trials whose books wait to be compared.
    pub(super) fn trials(&mut self) {
        let trials = self.app.held::<Lab>().map_or(&[][..], |lab| &lab.trials);
        for trial in trials.iter().filter(|trial| !trial.open.is_empty()) {
            let (open, arms) = (trial.open.len(), trial.arms.join(" and "));
            let help = format!("{arms}: {open} pairs of books for you to compare. {}", trial.why);
            let opens = ActionStyle { opens: true, ..ActionStyle::default() };
            let compare = self.action(&format!("{COMPARE}{}", trial.id), "Compare", opens, None);
            self.row(&format!("Trial {}", trial.id), kotlin::trim(&help), None, compare);
        }
    }
}
