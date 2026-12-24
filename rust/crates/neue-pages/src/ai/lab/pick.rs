//! The person's pick (`LabPickDialog.kt`): one pair at a time, two books on one deck as Left and Right, the sides from the
//! trial's seed and never the arm, and one tap for the better, with a word why. The only place a pick is written, and a chapter of
//! a book chosen kept in the person's guide, or taken out of it again.

use neue_core::ai::lab::lab_judge::Pick;
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;

use super::{Lab, Trial};
use crate::ai::context::labelled;
use crate::ai::course::monitor::first;
use crate::desk::Input;
use crate::lab::Labs;
use crate::parts::{self, Writing, Wrote};
use crate::reader::exports::{self, Exports};
use crate::shell::{After, App, Dialog, Field};

const CLOSE: &str = "ai:lab:close";
const LATER: &str = "ai:lab:later";
const LEFT: &str = "ai:lab:left";
const RIGHT: &str = "ai:lab:right";
const READ: &str = "ai:lab:read";
const READS_LEFT: &str = "ai:lab:reads:left";
const READS_RIGHT: &str = "ai:lab:reads:right";
const WHY: &str = "ai:lab:why";
/// What keeping a chapter begins with, then the run and the chapter; and undoing one kept, then the run and its title.
const KEEP: &str = "ai:lab:keep:";
const UNDO: &str = "ai:lab:undo:";

/// The most characters of a why.
const MOST: usize = 400;

#[derive(Default)]
struct Picking {
    trial: String,
    /// The pair the words below are of.
    pair: Option<i32>,
    why: String,
    /// The run whose book reads better, asked apart from which teaches better.
    reads: Option<String>,
    writing: Option<Writing>,
    /// Why what was asked last could not be done.
    problem: Option<String>,
    /// The two books were asked for, and why they are not open may still come.
    opens: bool,
}

/// The dialog opened on the trial called `id`.
pub fn open(app: &mut App, id: &str) {
    app.open_dialog(Picking { trial: id.to_string(), ..Picking::default() });
}

impl Picking {
    fn of<'a>(&self, app: &'a App) -> Option<&'a Trial> {
        app.held::<Lab>()?.trial(&self.trial)
    }

    /// The pair asked about now.
    fn now(&self, app: &App) -> Option<Pick> {
        self.of(app)?.open.first().cloned()
    }

    /// What was said of a pair, where it is `pair`'s: another's is let go.
    fn fresh(&mut self, pair: Option<i32>) {
        if self.pair != pair {
            (self.pair, self.reads, self.writing) = (pair, None, None);
            (self.problem, self.opens) = (None, false);
            self.why = String::new();
        }
    }

    fn chooses(&mut self, app: &mut App, run: Option<String>, pick: Pick) {
        let pick = Pick { chosen: run, why: kotlin::trim(&self.why).to_string(), reads: self.reads.clone(), ..pick };
        if let Err(why) = super::picked(app, &self.trial, &pick) {
            self.problem = Some(format!("Your pick could not be kept: {why}"));
            return;
        }
        let now = self.now(app).map(|pick| pick.pair);
        if now != self.pair {
            exports::drop_pair(app);
        }
        self.fresh(now);
    }

    /// `labs.keepDraft`, `labs.undoDraft`: the chapter `name` says, by the person's own press.
    fn drafted(&mut self, app: &mut App, name: &str) {
        let (keeps, of) = name.strip_prefix(KEEP).map_or((false, name.strip_prefix(UNDO)), |of| (true, Some(of)));
        let Some((run, of)) = of.and_then(|of| of.split_once(':')) else { return };
        let done = app.with(|labs: &mut Labs, app| {
            if keeps { labs.keep_draft(app, &self.trial, run, of) } else { labs.undo_draft(app, &self.trial, run, of) }
        });
        (self.problem, self.opens) = (done.err(), false);
        super::reread(app);
    }

    /// Why what was asked last could not be done, the two books that were being made among it.
    fn problem(&self, kit: &Kit, app: &App) -> Option<Node> {
        let refused = || app.held::<Exports>().filter(|_| self.opens).and_then(|made| made.refused.as_ref());
        self.problem.as_ref().or_else(refused).map(|why| kit.words(why, true, false))
    }

    fn drafts(kit: &Kit, trial: &Trial) -> Vec<Node> {
        let about = "Drafts from the books you chose, a chapter at a time: Keep puts it in your guide, checked as the guide \
                     checks every chapter (a chapter you have is replaced only if you have not changed it since); Undo puts back \
                     what was there. The other book's draft stays in the lab beside it.";
        let row = |offer: &super::Offer| {
            let mut parts = vec![kit.words(&offer.title, false, false)];
            let (says, does) = if offer.kept {
                ("Undo", format!("{UNDO}{}:{}", offer.run, offer.title))
            } else {
                ("Keep in my guide", format!("{KEEP}{}:{}", offer.run, offer.id))
            };
            if offer.kept {
                parts.push(kit.words("Kept", false, true));
            }
            parts.push(kit.action(says, ActionStyle::default()).pressing(Press::new(does)));
            Node::row(kit.px(12.0), Bias::CENTER, parts).with(Modifier::FillMaxWidth)
        };
        let mut parts = vec![kit.words(about, false, false)];
        parts.extend(trial.offers.iter().map(row));
        parts
    }
}

impl Dialog for Picking {
    fn title(&self, _: &App) -> String {
        "Which book teaches better?".to_string()
    }

    fn describes(&self, app: &App) -> Option<String> {
        let open = self.of(app).map_or(0, |trial| trial.open.len());
        Some(if open == 0 {
            "Every pair of this trial is picked. Thank you.".to_string()
        } else {
            format!(
                "{open} to compare. Two books on the same deck, written two ways. Open them side by side, read them as a \
                 player, and choose the one that would make you play the deck better. Which way wrote which is not shown."
            )
        })
    }

    fn width(&self) -> f32 {
        560.0
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let trial = self.of(app)?;
        let mut parts = Vec::new();
        if !trial.offers.is_empty() {
            parts.extend(Self::drafts(kit, trial));
            parts.extend(self.problem(kit, app).filter(|_| trial.open.is_empty()));
        }
        if let Some(pick) = trial.open.first() {
            let goes = ActionStyle { goes: true, ..ActionStyle::default() };
            let both = kit.action("Open both side by side", goes).pressing(Press::new(READ));
            let pair = kit.words(&format!("Pair {}", pick.pair.wrapping_add(1)), false, true);
            parts.push(
                Node::row(kit.px(12.0), Bias::CENTER, vec![both.outside(vec![kit.flush_start()]), pair])
                    .with(Modifier::FillMaxWidth),
            );
            parts.extend(self.problem(kit, app));
            let side = |says: &str, name: &str, run: &String| {
                let on = self.pair == Some(pick.pair) && self.reads.as_ref() == Some(run);
                kit.action(says, ActionStyle { toggled: Some(on), ..ActionStyle::default() }).pressing(Press::new(name))
            };
            let reads = vec![
                kit.words("Reads better (optional):", false, false),
                side("Left", READS_LEFT, &pick.left),
                side("Right", READS_RIGHT, &pick.right),
            ];
            parts.push(Node::row(kit.px(8.0), Bias::CENTER, reads));
            let (said, caret) = parts::written(self.writing.as_ref(), WHY, &self.why);
            let example = "clearer lines, wrong ruling, too long\u{2026}";
            let field = kit.dense_typed(said, example, caret).outside(vec![Modifier::FillMaxWidth]);
            let field = labelled(kit, "Why, in a word (optional)", vec![field]);
            parts.push(field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(WHY))]));
        }
        Some(Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let ways: &[(&str, &str)] = if self.now(app).is_some() {
            &[("Not now", LATER), ("Left", LEFT), ("Right", RIGHT)]
        } else {
            &[("Close", CLOSE)]
        };
        ways.iter().map(|(says, name)| kit.action(says, ActionStyle::default()).pressing(Press::new(*name))).collect()
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if name == CLOSE {
            return After::Closes;
        }
        if name.starts_with(KEEP) || name.starts_with(UNDO) {
            self.drafted(app, name);
            return After::Stays;
        }
        let Some(pick) = self.now(app) else { return After::Stays };
        self.fresh(Some(pick.pair));
        match name {
            LATER => self.chooses(app, None, pick),
            LEFT => self.chooses(app, Some(pick.left.clone()), pick),
            RIGHT => self.chooses(app, Some(pick.right.clone()), pick),
            READ => {
                let opened = app.with(|labs: &mut Labs, app| labs.open_pair(app, &self.trial, &pick));
                (self.opens, self.problem) = (opened.is_ok(), opened.err());
            }
            READS_LEFT | READS_RIGHT => {
                let run = if name == READS_LEFT { pick.left } else { pick.right };
                self.reads = Some(run).filter(|run| self.reads.as_ref() != Some(run));
            }
            WHY => self.writing = Some(Writing::new(WHY, &self.why, false)),
            _ => {}
        }
        After::Stays
    }

    fn typed(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Typed(words))
    }

    fn key(&mut self, _: &mut App, key: &str) -> bool {
        self.takes(&Input::Key(key, false, false, false))
    }

    fn said(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|writing| writing.field.text())
    }
}

impl Picking {
    fn takes(&mut self, input: &Input<'_>) -> bool {
        let Some(writing) = &mut self.writing else { return false };
        match writing.takes(input) {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => self.writing = None,
            Wrote::Changed => {
                self.why = first(writing.field.text(), MOST);
                writing.kept(self.why.clone());
            }
        }
        true
    }
}
