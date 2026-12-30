//! What is weak in how Ai works (improvement 133): counted by the app's own code from what it has recorded already, the largest loss first,
//! each line with the files it was read from. No model is asked, and nothing here proposes, tries or changes anything: it shows.
//!
//! It is off until the person turns it on in Settings, in a file of this device's own ([`DEVICE`]) that neither a sync nor a backup takes:
//! a setting would have gone to every device. The rules of what is counted and how it is ranked are [`neue_core::ai::better::weak`]'s.

mod read;
mod words;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use neue_core::ai::better::weak::{self, Found, Group};
use neue_core::ai::evidence::ledger;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_profile::DataRoot;
use skia_safe::textlayout::TextAlign;

use super::context::form;
use super::crews;
use super::memory::{place, to_disk};
use crate::library;
use crate::prep::Prep;
use crate::shell::{After, App, Dialog, Held};
use crate::webs::Webs;
use crate::work::{Came, Work};

/// The person's yes to it, under Ai's folder: this device's alone.
pub(crate) const DEVICE: &str = "better/device.json";
const ON: &str = "{\"weak\":true}";
const OFF: &str = "{\"weak\":false}";

const CLOSE: &str = "ai:weak:close";
/// A line's files all named, or the first of them: by its place.
const FILES: &str = "ai:weak:files:";
/// A group's lines that are next to nothing, shown or not: by its place.
const SMALL: &str = "ai:weak:small:";
/// How many files a line names by itself: none on a phone, where they took a third of the page.
const NAMED: usize = 2;

/// The groups, in the order they stand.
const GROUPS: [Group; 2] = [Group::Outcome, Group::Effort];

/// Whether the person turned it on here.
pub(crate) struct Allowed(bool);

impl Held for Allowed {
    fn make(app: &App) -> Self {
        Allowed(app.folder.as_ref().is_some_and(kept))
    }
}

/// What the file says. One that does not read says nothing, and nothing is off.
fn kept(root: &DataRoot) -> bool {
    let text = root.read(&place(DEVICE)).ok().and_then(|bytes| String::from_utf8(bytes).ok());
    let said = text.and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
    said.is_some_and(|said| said["weak"].as_bool() == Some(true))
}

/// The file read, for the page that shows whether it is on.
pub(crate) fn opened(app: &mut App) {
    app.with(|allowed: &mut Allowed, app| *allowed = Allowed::make(app));
}

/// Whether it is on.
pub(crate) fn on(app: &App) -> bool {
    app.held::<Allowed>().is_some_and(|allowed| allowed.0)
}

/// Turned on or off by the person. What cannot be kept is said, and is not so.
pub(crate) fn turn(app: &mut App, to: bool) {
    let Some(root) = app.folder.clone() else {
        return app.note("This window keeps nothing, so it cannot be turned on".to_string());
    };
    match to_disk(&root, DEVICE, if to { ON } else { OFF }) {
        Ok(()) => app.with(|allowed: &mut Allowed, _| allowed.0 = to),
        Err(why) => app.note(format!("That could not be kept: {why}")),
    }
}

/// The list, as it is read and once it is.
struct List {
    found: Option<Rc<Found>>,
    said: Option<String>,
    work: Option<Work<Found>>,
    /// The lines whose files are all named.
    open: BTreeSet<usize>,
    /// The groups whose lines that are next to nothing are shown.
    small: BTreeSet<Group>,
}

/// It opened, where the person has turned it on.
pub(crate) fn open(app: &mut App) {
    if !on(app) {
        return;
    }
    let mut list = List { found: None, said: None, work: None, open: BTreeSet::new(), small: BTreeSet::new() };
    match begun(app) {
        Ok(work) => list.work = Some(work),
        Err(why) => list.said = Some(why),
    }
    app.open_dialog(list);
}

/// The records being read, away from the window.
fn begun(app: &mut App) -> Result<Work<Found>, String> {
    let root = app.folder.clone().ok_or("This window keeps nothing, so nothing is recorded in it.")?;
    let games = app.with(|prep: &mut Prep, _| prep.doc().games.clone());
    let saved: &[_] = app.held::<Webs>().map(Webs::saved).unwrap_or_default();
    let cards = &app.builder.cards;
    let prints = |deck| ledger::prints(deck, Some(&|id| cards.by_id(id)));
    let decks: HashMap<String, Vec<String>> =
        saved.iter().map(|deck| (deck.entry.id.clone(), prints(&deck.entry.deck))).collect();
    let working = crews::engine(app).map(|engine| engine.working()).unwrap_or_default();
    let at_work: HashSet<String> = working.into_iter().map(|(conversation, _)| conversation).collect();
    let now = library::now();
    Work::begin("What is weak", app.waker.clone(), move |asked, tell| {
        let records = read::records(&root, read::Window { games, decks, at_work }, now, asked);
        if !asked.stopped() {
            tell.say(weak::found(&records, now));
        }
    })
}

impl List {
    /// A group's lines under its name, each with its place among them all: those that are next to nothing on a press, at its end.
    fn group(&self, kit: &Kit, app: &App, found: &Found, group: Group) -> Option<Node> {
        let lines = found.lines.iter().enumerate().filter(|(_, line)| line.kind.group() == group);
        let (small, large): (Vec<_>, Vec<_>) = lines.partition(|(_, line)| line.slight());
        if small.is_empty() && large.is_empty() {
            return None;
        }
        let draw = |(at, line): &(usize, &weak::Weak)| self.line(kit, app, *at, line);
        let mut parts = vec![kit.section(words::group(group))];
        parts.extend(large.iter().map(draw));
        if !small.is_empty() {
            let shown = self.small.contains(&group);
            let place = GROUPS.iter().position(|of| *of == group).unwrap_or_default();
            parts.push(way(kit, &words::small(small.len(), shown), format!("{SMALL}{place}")));
            parts.extend(small.iter().filter(|_| shown).map(draw));
        }
        Some(Node::column(kit.px(8.0), Bias::START, parts).with(Modifier::FillMaxWidth))
    }

    fn line(&self, kit: &Kit, app: &App, at: usize, line: &weak::Weak) -> Node {
        let named = |id: &str| app.held::<Webs>().and_then(|webs| webs.deck(id)).map(|deck| deck.entry.name.clone());
        let title = words::title(line, &named, app.assistant());
        let title = kit.nu_text(&title, Role::Text, kit.colors.ink, Some(3), TextAlign::Left);
        let all = self.open.contains(&at);
        let mut parts = vec![title, kit.words(&words::count(line), false, true)];
        let named = if app.builder.form.phone() { 0 } else { NAMED };
        if all || named > 0 {
            parts.push(kit.words(&words::files(&line.files, if all { usize::MAX } else { named }), false, true));
        }
        if line.files.len() > named {
            parts.push(way(kit, words::naming(all, named), format!("{FILES}{at}")));
        }
        Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth)
    }
}

/// What a press does, in words that stand with the others.
fn way(kit: &Kit, says: &str, name: String) -> Node {
    kit.action(says, ActionStyle::default()).pressing(Press::new(name)).outside(vec![kit.flush_start()])
}

/// One of them turned round.
fn turned<T: Ord>(all: &mut BTreeSet<T>, one: T) {
    if !all.remove(&one) {
        all.insert(one);
    }
}

impl Dialog for List {
    fn title(&self, _: &App) -> String {
        "What is weak".to_string()
    }

    fn describes(&self, app: &App) -> Option<String> {
        Some(format!(
            "How {}'s work fell short, counted by the app from what it has recorded on this device. Your own games stand here too: \
             they show what a deck's plan came to. The largest loss comes first, by how much was surely lost, so two of two never \
             stand above forty of a hundred. No model is asked, and nothing is changed.",
            app.assistant()
        ))
    }

    fn width(&self) -> f32 {
        720.0
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let Some(found) = &self.found else {
            return Some(kit.words(self.said.as_deref().unwrap_or("Reading\u{2026}"), false, true));
        };
        let mut parts = Vec::new();
        parts.extend(GROUPS.into_iter().filter_map(|group| self.group(kit, app, found, group)));
        if parts.is_empty() {
            parts.push(kit.words(words::NONE, false, true));
        }
        let mut apart = vec![kit.section("What proven things cost")];
        apart.extend(words::cost(found.cost).iter().map(|words| kit.words(words, false, true)));
        parts.push(Node::column(0, Bias::START, apart).with(Modifier::FillMaxWidth));
        let missing: Vec<String> =
            words::absent(&found.absent).into_iter().chain(words::unread(&found.unread)).collect();
        if !missing.is_empty() {
            let mut said = vec![kit.section("Not counted")];
            said.extend(missing.iter().map(|words| kit.words(words, false, true)));
            parts.push(Node::column(0, Bias::START, said).with(Modifier::FillMaxWidth));
        }
        Some(form(kit, parts))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        vec![kit.action("Close", ActionStyle::default()).pressing(Press::new(CLOSE))]
    }

    fn chose(&mut self, _: &mut App, name: &str) -> After {
        if name == CLOSE {
            return After::Closes;
        }
        let place = |of: &str| name.strip_prefix(of).and_then(|at| at.parse::<usize>().ok());
        if let Some(at) = place(FILES) {
            turned(&mut self.open, at);
        } else if let Some(group) = place(SMALL).and_then(|at| GROUPS.get(at)) {
            turned(&mut self.small, *group);
        }
        After::Stays
    }

    fn lives(&mut self, _: &mut App, _: bool, _: i64) -> bool {
        match self.work.as_ref().and_then(Work::next) {
            Some(Came::Found(found)) => self.found = Some(Rc::new(found)),
            Some(Came::Died(why)) => self.said = Some(format!("What is recorded could not be read: {why}")),
            Some(Came::Over) => self.work = None,
            None => return false,
        }
        true
    }
}
