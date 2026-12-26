//! Sleep over a deck's brain, as the person asks for it (`BrainPane`'s sleep, Phase W): begun by a press, by code alone, with Ai
//! or a Deep one whose cost is said first; then each change it would make, kept or undone by the person one at a time.
//! Everything of it is worked out away from the window, and nothing changes a brain but a Keep or an Undo.

use std::sync::Arc;

use neue_core::ai::brain::sleep::sleep::{KEPT, REFUSED, SleepOp, SleepRecord};
use neue_core::ai::brain::sleep::{sleep_profile, sleep_words};
use neue_core::kotlin;
use neue_core::stored::generated::{AiPrefs, SleepProfile};
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use crate::ai::crews::{self, Sleeps};
use crate::parts::Writing;
use crate::shell::{App, Waker};
use crate::study::halt::Halt;
use crate::tools::Until;
use crate::work::{Came, Work};

/// Every control of it begins with this.
pub(super) const OWN: &str = "ai:sleep:";
const LIGHT: &str = "ai:sleep:light";
const WITH_AI: &str = "ai:sleep:with-ai";
pub(super) const MINUTES: &str = "ai:sleep:minutes";
const DEEP: &str = "ai:sleep:deep";
const REVIEW: &str = "ai:sleep:review";
/// One change's Keep or Undo, by its number in the sleep.
const DECIDE: &str = "ai:sleep:decide:";

/// What is known of a deck's sleeps, as it is found.
enum Looked {
    /// The newest, as it is kept; and again once a Deep one's batch has ended.
    Sleep(Option<Box<SleepRecord>>),
    /// Why one is suggested now.
    Suggested(Option<String>),
}

/// What a press began.
enum Did {
    /// A sleep, or why it was none.
    Slept(Result<Box<SleepRecord>, String>),
    /// What a Deep one would cost.
    Cost(String),
    /// A change kept or undone, or why it stands.
    Decided(bool, Result<(), String>),
}

/// Sleep on one deck, for as long as its brain is open. Let go of, a sleep with Ai under way ends.
pub(super) struct Sleeping {
    deck: String,
    sleeps: Arc<dyn Sleeps>,
    waker: Waker,
    newest: Option<Box<SleepRecord>>,
    suggested: Option<String>,
    looking: Option<Work<Looked>>,
    doing: Vec<Work<Did>>,
    /// A sleep is under way.
    pub asleep: bool,
    /// What ends whatever of it asks a model, there before that is begun.
    halt: Halt,
    /// Its changes stand in the place of what it knows.
    reviewing: bool,
    minutes: String,
    /// What a Deep one would cost, once it was asked for: the next press begins it.
    cost: Option<String>,
    note: Option<String>,
}

impl Drop for Sleeping {
    fn drop(&mut self) {
        self.halt.stop();
    }
}

/// `prefs.sleep.words(…)`: how long, how dear, on what and how hard.
fn said_of(ai: &AiPrefs) -> String {
    let on = ai.connections.iter().find(|c| c.id == ai.sleep_connection);
    let on = on.map_or("", |c| if kotlin::is_blank(&c.label) { &c.provider } else { &c.label });
    sleep_profile::words(&SleepProfile { connection: ai.sleep_connection.clone(), ..ai.sleep.clone() }, on)
}

impl Sleeping {
    /// Over `deck`; none where this app has no Sleep.
    pub fn of(app: &App, deck: &str) -> Option<Self> {
        let mut own = Sleeping {
            deck: deck.to_string(),
            sleeps: crews::sleeps(app)?,
            waker: app.waker.clone(),
            newest: None,
            suggested: None,
            looking: None,
            doing: Vec::new(),
            asleep: false,
            halt: Halt::default(),
            reviewing: false,
            minutes: app.settings().ai.sleep.minutes.to_string(),
            cost: None,
            note: None,
        };
        own.look();
        Some(own)
    }

    /// The newest sleep read again. A Deep one that waits for its batch is asked after each time.
    pub fn look(&mut self) {
        let (sleeps, deck, until) = (self.sleeps.clone(), self.deck.clone(), self.until());
        let looking = Work::begin("What Sleep did", self.waker.clone(), move |_, tell| {
            tell.say(Looked::Sleep(sleeps.sleeps(&deck).into_iter().next().map(Box::new)));
            tell.say(Looked::Suggested(sleeps.suggestion(&deck)));
            if let Ok(Some(ended)) = sleeps.resume(&deck, &until) {
                tell.say(Looked::Sleep(Some(Box::new(ended))));
            }
        });
        match looking {
            Ok(work) => self.looking = Some(work),
            Err(why) => self.note = Some(why),
        }
    }

    /// Until this is let go of.
    fn until(&self) -> Until {
        let halt = self.halt.clone();
        Box::new(move |ends| Box::new(halt.also(ends)))
    }

    fn does(&mut self, what: impl FnOnce(&dyn Sleeps, &str) -> Did + Send + 'static) -> bool {
        let (sleeps, deck) = (self.sleeps.clone(), self.deck.clone());
        match Work::begin("Sleep", self.waker.clone(), move |_, tell| tell.say(what(&*sleeps, &deck))) {
            Ok(work) => {
                self.doing.push(work);
                true
            }
            Err(why) => {
                self.note = Some(why);
                false
            }
        }
    }

    fn sleeps(&mut self, how: impl FnOnce(&dyn Sleeps, &str, &Until) -> Result<SleepRecord, String> + Send + 'static) {
        let until = self.until();
        self.asleep = self.does(move |sleeps, deck| Did::Slept(how(sleeps, deck, &until).map(Box::new)));
    }

    /// What was typed for the minutes: digits, three at most.
    pub fn typed(&mut self, words: &str) -> &str {
        self.minutes = words.chars().filter(char::is_ascii_digit).take(3).collect();
        &self.minutes
    }

    /// The keys put in the minutes.
    pub fn write(&self) -> Writing {
        Writing::new(MINUTES, &self.minutes, false)
    }

    fn minutes(&self) -> i32 {
        self.minutes.parse().unwrap_or(10)
    }

    pub fn chose(&mut self, name: &str) {
        let minutes = self.minutes();
        match name {
            LIGHT if !self.asleep => self.sleeps(|sleeps, deck, _| sleeps.light(deck)),
            WITH_AI if !self.asleep => self.sleeps(move |sleeps, deck, until| sleeps.with_ai(deck, minutes, until)),
            DEEP if self.asleep => {}
            // Its cost is said first; the person begins it.
            DEEP if self.cost.is_none() => _ = self.does(|sleeps, deck| Did::Cost(sleeps.estimate(deck))),
            DEEP => {
                self.cost = None;
                self.sleeps(move |sleeps, deck, until| sleeps.deep(deck, minutes, until));
            }
            REVIEW => self.reviewing = !self.reviewing,
            _ => {
                let op = name.strip_prefix(DECIDE).and_then(|n| n.parse::<i32>().ok());
                let of = self.newest.as_ref().and_then(|r| Some((r.n, r.ops.iter().find(|o| Some(o.n) == op)?)));
                let Some((n, op)) = of.filter(|(_, op)| op.status != REFUSED) else { return };
                let (op, keep) = (op.n, op.status != KEPT);
                self.does(move |sleeps, deck| Did::Decided(keep, sleeps.decide(deck, n, op, keep).map(|_| ())));
            }
        }
    }

    /// What came of it since: whether any of it is drawn, and whether the brain is to be read again.
    pub fn hears(&mut self) -> (bool, bool) {
        let (mut drawn, mut moved) = (false, false);
        while let Some(came) = self.looking.as_ref().and_then(Work::next) {
            drawn = true;
            match came {
                Came::Found(Looked::Sleep(newest)) => self.newest = newest,
                Came::Found(Looked::Suggested(why)) => self.suggested = why,
                Came::Died(why) => self.note = Some(format!("What Sleep did cannot be read: {why}")),
                Came::Over => self.looking = None,
            }
        }
        let mut left = Vec::new();
        for work in std::mem::take(&mut self.doing) {
            let Some(came) = work.next() else {
                left.push(work);
                continue;
            };
            drawn = true;
            match came {
                Came::Found(Did::Cost(words)) => self.cost = Some(words),
                Came::Found(Did::Slept(slept)) => {
                    self.note = Some(slept.map_or_else(|why| why, |r| sleep_words::summary(&r)));
                    (self.asleep, self.reviewing, moved) = (false, true, true);
                }
                Came::Found(Did::Decided(keep, done)) => {
                    let said = if keep { "Kept." } else { "Undone." };
                    self.note = Some(done.map_or_else(|why| why, |()| said.to_string()));
                    moved = true;
                }
                Came::Died(why) => {
                    self.note = Some(why);
                    self.asleep = false;
                }
                Came::Over => {}
            }
        }
        self.doing = left;
        if moved {
            self.look();
        }
        (drawn, moved)
    }

    /// What is asked of it and what it says, over the list.
    pub fn draw(&self, kit: &Kit, app: &App, writing: Option<&Writing>, narrow: bool) -> Vec<Node> {
        let why = if self.asleep { "Sleeping" } else { "No connection for Sleep" };
        let without = self.asleep || !self.sleeps.connected();
        let action = |words: &str, name: &str, opens: bool, off: bool| {
            let style = ActionStyle { opens, disabled: off, ..ActionStyle::default() };
            kit.action(words, style).pressing(Press::new(name).unless(off, Some(why)))
        };
        let caret = writing.filter(|writing| writing.name == MINUTES).map(|writing| writing.field.caret());
        let minutes = kit.dense_typed(&self.minutes, "min", caret);
        let minutes = minutes.outside(vec![Modifier::Width(kit.px(56.0)), Modifier::Press(Press::field(MINUTES))]);
        let profile = kit.nu_text(&said_of(&app.settings().ai), Role::Text, kit.colors.ink, Some(2), TextAlign::Left);
        let deep = if self.cost.is_none() { "Deep" } else { "Start Deep sleep" };
        let mut actions = vec![
            action(if self.asleep { "Sleeping\u{2026}" } else { "Sleep" }, LIGHT, false, self.asleep),
            action("Sleep with Ai", WITH_AI, false, without),
            minutes,
            profile,
            action(deep, DEEP, self.cost.is_none(), without),
        ];
        actions.extend(self.newest.as_ref().map(|r| {
            let words = if self.reviewing { "Back to what it knows".into() } else { format!("Review sleep {}", r.n) };
            action(&words, REVIEW, false, false)
        }));
        // On a narrow window they go on to another line, where Kotlin's run out of sight.
        let actions =
            if narrow { Node::flow_across(0, Bias::CENTER, 0, actions) } else { Node::row(0, Bias::CENTER, actions) };
        let about = "Sleep tidies by code alone: what is said twice becomes one, and what others cover cools. It never loses \
                     a source, a number, a check, your own words or a refutation, and nothing changes until you keep it.";
        let mut parts = vec![actions.outside(vec![kit.flush_start()]), kit.words(about, false, true)];
        parts.extend(self.suggested.as_ref().map(|why| kit.words(&format!("Sleep suggested: {why}."), false, false)));
        parts.extend(self.cost.iter().chain(&self.note).map(|words| kit.words(words, false, false)));
        parts
    }

    /// The sleep whose changes are read in the list's place.
    pub fn reviewed(&self) -> Option<&SleepRecord> {
        self.newest.as_deref().filter(|_| self.reviewing)
    }

    /// The review's row `at`: what the sleep did, then each change it would make.
    pub fn row(kit: &Kit, of: &SleepRecord, at: usize) -> Node {
        let Some(op) = at.checked_sub(1).and_then(|at| of.ops.get(at)) else {
            return kit.words(&sleep_words::summary(of), false, false);
        };
        Self::change(kit, op)
    }

    fn change(kit: &Kit, op: &SleepOp) -> Node {
        let kept = op.status == KEPT;
        let words = kit.nu_text(&sleep_words::op(op), Role::Text, kit.colors.ink, Some(3), TextAlign::Left);
        let head = vec![kit.label(sleep_words::status(op), !kept), words.weighted(1.0, true)];
        let foot = if op.status == REFUSED {
            kit.label(&op.refused, true)
        } else {
            let press = Press::new(format!("{DECIDE}{}", op.n));
            let action = kit.action(if kept { "Undo" } else { "Keep" }, ActionStyle::default()).pressing(press);
            Node::row(0, Bias::START, vec![action]).outside(vec![kit.flush_start()])
        };
        Node::column(kit.px(4.0), Bias::START, vec![Node::row(kit.px(8.0), Bias::CENTER, head), foot])
    }
}
