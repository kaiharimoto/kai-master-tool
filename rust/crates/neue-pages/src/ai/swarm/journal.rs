//! The advisor's journal (`SwarmJournalDialog.kt`): every decision of every campaign on this desk, the newest first, with who
//! decided and why. The person agrees with one, and taps it good or not good, here; undoing a Keep or keeping what was undone
//! runs the app's gates again.

use std::rc::Rc;

use neue_core::ai::crew::routes;
use neue_core::ai::feedback::{self as taps, GOOD, NOT_GOOD};
use neue_core::ai::swarm::keep::keep_journal::{self, DESK, JournalEntry, JournalOutcome};
use neue_core::ai::swarm::swarm_paths;
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use neue_profile::DataRoot;
use skia_safe::textlayout::TextAlign;

use crate::ai::context::form;
use crate::ai::crews;
use crate::ai::feedback;
use crate::shell::{After, App, Dialog};
use crate::work::{Came, Work};

const CLOSE: &str = "ai:journal:close";
/// What each action of an entry begins with, then its number and its campaign: never its place, which another takes as the
/// journal is read again.
const UNDO: &str = "ai:journal:undo:";
const KEEP: &str = "ai:journal:keep:";
const AGREE: &str = "ai:journal:agree:";
const TAP: &str = "ai:journal:good:";
const NOT: &str = "ai:journal:bad:";

/// The most entries shown, but for those held for the person, which are shown whatever their age.
const MOST: usize = 200;

const OUTCOMES: [JournalOutcome; 5] = [
    JournalOutcome::Kept,
    JournalOutcome::Undone,
    JournalOutcome::Held,
    JournalOutcome::Refused,
    JournalOutcome::Waiting,
];

struct Journal {
    /// Each draft's latest decision, the newest first.
    standing: Rc<Vec<JournalEntry>>,
    /// Whether it has been read at all.
    read: bool,
    said: String,
    reading: Option<Work<Vec<JournalEntry>>>,
    /// The person's undo or keep under way: the gates run again, and what came of it is said.
    reversing: Option<Work<String>>,
}

fn words(root: &DataRoot, path: &str) -> Option<String> {
    String::from_utf8(root.read(path).ok()?).ok()
}

/// The journal of `campaign`, and where it is kept.
fn journal(root: &DataRoot, campaign: &str) -> (String, Vec<JournalEntry>) {
    let path = format!("ai/{}", swarm_paths::journal(campaign));
    let all = keep_journal::read(words(root, &path).as_deref());
    (path, all)
}

/// Every campaign's standing decisions, the newest first.
fn standing(root: &DataRoot) -> Vec<JournalEntry> {
    let mut campaigns = root.list(&format!("ai/{}", swarm_paths::ROOT)).unwrap_or_default();
    campaigns.sort_unstable();
    let all: Vec<JournalEntry> = campaigns.iter().flat_map(|campaign| journal(root, campaign).1).collect();
    // By what each says it is of, as they are first met.
    let mut of: Vec<(String, Vec<JournalEntry>)> = Vec::new();
    for entry in all {
        match of.iter_mut().find(|(campaign, _)| *campaign == entry.campaign) {
            Some((_, own)) => own.push(entry),
            None => of.push((entry.campaign.clone(), vec![entry])),
        }
    }
    let mut out: Vec<JournalEntry> = of.iter().flat_map(|(_, own)| keep_journal::standing(own)).cloned().collect();
    out.sort_by_key(|entry| std::cmp::Reverse(entry.at));
    out
}

/// The journal opened.
pub fn open(app: &mut App) {
    let mut journal =
        Journal { standing: Rc::default(), read: false, said: String::new(), reading: None, reversing: None };
    journal.read(app);
    app.open_dialog(journal);
}

/// The entry agreed with: a line of its own at the journal's end, counted for how well the advisor judges. Whether it was kept.
fn agree(root: &DataRoot, of: &JournalEntry) -> bool {
    let (path, all) = journal(root, &of.campaign);
    let Some(of) = all.iter().find(|entry| entry.n == of.n) else { return false };
    let agreed = keep_journal::agreement(&all, of, DESK, crate::library::now(), false);
    let Ok(line) = keep_journal::line(&agreed) else { return false };
    // A last line cut short by a crash is ended first, so it alone is lost.
    let cut = root.read(&path).is_ok_and(|kept| kept.last().is_some_and(|last| *last != b'\n'));
    root.append(&path, format!("{}{line}", if cut { "\n" } else { "" }).as_bytes()).is_ok()
}

impl Journal {
    fn read(&mut self, app: &App) {
        let Some(root) = app.folder.clone() else { return };
        self.reading = Work::begin("ai-journal", app.waker.clone(), move |_, tell| tell.say(standing(&root))).ok();
    }

    /// One turned round by the person, one at a time: the gates may take a while.
    fn reverse(&mut self, app: &App, campaign: String, n: i32, keep: bool) {
        if self.reversing.is_some() {
            self.said = "Wait for the one under way.".to_string();
            return;
        }
        let Some(swarm) = crews::swarm(app) else {
            self.said = "Heavy Swarm does not run here.".to_string();
            return;
        };
        let work = Work::begin("ai-journal-reverse", app.waker.clone(), move |_, tell| {
            tell.say(swarm.reverse(&campaign, n, keep));
        });
        match work {
            Ok(work) => {
                self.said = "The gates run again\u{2026}".to_string();
                self.reversing = Some(work);
            }
            Err(why) => self.said = why,
        }
    }

    /// The entry an action named `lead` and the rest is of.
    fn at(&self, name: &str, lead: &str) -> Option<&JournalEntry> {
        let (n, campaign) = name.strip_prefix(lead)?.split_once(':')?;
        let n: i32 = n.parse().ok()?;
        self.standing.iter().find(|entry| entry.n == n && entry.campaign == campaign)
    }

    fn entry(kit: &Kit, e: &JournalEntry) -> Node {
        let words = |said: &str| kit.words(said, false, false);
        let mut about = format!("{} by {}", routes::capital(e.outcome.word()), e.by.words());
        if e.same_model {
            about.push_str(" \u{b7} judged by the model that wrote it");
        }
        if e.outside_sourced() {
            about.push_str(" \u{b7} read from outside");
        }
        if e.sure > 0 {
            about.push_str(&format!(" \u{b7} sure {}/5", e.sure));
        }
        let title = format!("{}. {}", e.n, e.title);
        let title = kit.nu_text(&title, Role::Text, kit.colors.ink, Some(2), TextAlign::Left);
        let mut parts = vec![title, words(&about)];
        parts.extend(e.reasons.iter().take(4).map(|reason| words(&format!("\u{2013} {reason}"))));
        if !kotlin::is_blank(&e.why) {
            parts.push(words(&format!("Your words: {}", e.why)));
        }
        let mut ways = Vec::new();
        let mut way = |says: &str, of: &str| {
            ways.push(
                kit.action(says, ActionStyle::default()).pressing(Press::new(format!("{of}{}:{}", e.n, e.campaign))),
            );
        };
        // One held whose undo was kept may be undone here too.
        if e.outcome == JournalOutcome::Kept || (e.outcome == JournalOutcome::Held && !e.undo.is_empty()) {
            way("Undo", UNDO);
        }
        if matches!(e.outcome, JournalOutcome::Undone | JournalOutcome::Held) {
            way("Keep", KEEP);
        }
        way("Agree", AGREE);
        way("Good", TAP);
        way("Not good", NOT);
        let between = kit.px((tokens().grid.unit * 2) as f32);
        parts.push(Node::row(between, Bias::START, ways).outside(vec![kit.flush_start()]));
        Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth)
    }
}

impl Dialog for Journal {
    fn title(&self, _: &App) -> String {
        "The advisor's journal".to_string()
    }

    fn describes(&self, _: &App) -> Option<String> {
        let about = "What the advisor kept, undid and held, and what the app's gates refused. Undo a Keep, or keep what it undid: \
                     the gates run again first, and your word never lifts one.";
        Some(about.to_string())
    }

    fn width(&self) -> f32 {
        720.0
    }

    fn body(&self, kit: &Kit, _: &App, _: i32) -> Option<Node> {
        let many = |of: &JournalOutcome| self.standing.iter().filter(|entry| entry.outcome == *of).count();
        let counts: Vec<String> = OUTCOMES.iter().map(|of| format!("{} {}", many(of), of.word())).collect();
        let mut head = vec![kit.label(&counts.join(" \u{b7} "), false)];
        if !kotlin::is_blank(&self.said) {
            head.push(kit.words(&self.said, false, true));
        }
        if !self.read && self.reading.is_some() {
            head.push(kit.words("Reading it\u{2026}", false, true));
        } else if self.standing.is_empty() {
            let none = "Nothing decided yet. Start a unit from Settings \u{203a} Ai \u{203a} Heavy Swarm.";
            head.push(kit.words(none, false, true));
        }
        let all = self.standing.iter().enumerate();
        let shown = all.filter(|(i, entry)| *i < MOST || entry.outcome == JournalOutcome::Held);
        let entries: Vec<Node> = shown.map(|(_, entry)| Self::entry(kit, entry)).collect();
        // Kotlin stops there and says nothing, and one held behind them had no Keep anywhere.
        let left = self.standing.len() - entries.len();
        if left > 0 {
            let s = if left == 1 { " is" } else { "s are" };
            head.push(kit.words(&format!("{left} older decision{s} not shown."), false, true));
        }
        let line = kit.px(tokens().grid.line as f32);
        Some(form(kit, vec![Node::column(0, Bias::START, head), Node::column(line, Bias::START, entries)]))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        vec![kit.action("Close", ActionStyle::default()).pressing(Press::new(CLOSE))]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if name == CLOSE {
            return After::Closes;
        }
        let taps = [(TAP, GOOD, "good"), (NOT, NOT_GOOD, "not good")];
        let turns = [(UNDO, false), (KEEP, true)];
        if let Some((entry, keep)) = turns.into_iter().find_map(|(of, keep)| Some((self.at(name, of)?, keep))) {
            let (campaign, n) = (entry.campaign.clone(), entry.n);
            self.reverse(app, campaign, n, keep);
        } else if let Some((entry, root)) = self.at(name, AGREE).zip(app.folder.as_ref()) {
            let kept = agree(root, entry);
            self.said = if kept { "Marked as looked at." } else { "That could not be marked." }.to_string();
            self.read(app);
        } else if let Some((entry, kind, says)) =
            taps.into_iter().find_map(|(of, kind, says)| Some((self.at(name, of)?, kind, says)))
        {
            let target = taps::swarm(&entry.campaign, entry.n);
            let kept = app.folder.as_ref().is_some_and(|root| feedback::tap(root, target, kind));
            self.said = if kept { format!("Marked {says}.") } else { "That could not be marked.".to_string() };
        }
        After::Stays
    }

    fn lives(&mut self, app: &mut App, _: bool, _: i64) -> bool {
        if let Some(came) = self.reversing.as_ref().and_then(Work::next) {
            self.reversing = None;
            self.said = match came {
                Came::Found(words) => words,
                Came::Died(why) => format!("That could not be done: {why}"),
                Came::Over => String::new(),
            };
            self.read(app);
            return true;
        }
        match self.reading.as_ref().and_then(Work::next) {
            Some(Came::Found(standing)) => self.standing = Rc::new(standing),
            Some(Came::Died(_)) => self.said = "The journal could not be read.".to_string(),
            _ => return false,
        }
        self.read = true;
        true
    }
}
