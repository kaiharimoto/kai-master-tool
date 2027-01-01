//! The crew's block in the conversation (`AiChat.kt`: `CrewBlock`, `CrewReviewRows`, `CrewElsewhere`): each agent's role, how it
//! stands and its latest line, the questions that wait, and what the agents wrote, each with Keep and Undo. Words, never colour.

use std::collections::HashSet;

use neue_core::ai::crew::crew_budget::ASK_AT;
use neue_core::ai::crew::crew_carry_on;
use neue_core::ai::crew::crew_clearing;
use neue_core::ai::crew::crew_fold::{CrewSnapshot, TaskState, TaskView};
use neue_core::ai::crew::crew_history::CrewHistory;
use neue_core::ai::crew::crew_review::{self, BOOK, CrewWrite, MEMORY, PLAYBOOK};
use neue_core::ai::crew::proven_alone;
use neue_core::ai::crew::run_profile::{NONE, RunBudget};
use neue_core::ai::crew::{crew_rules, routes, taint};
use neue_core::ai::feedback::{self as taps, GOOD, NOT_GOOD};
use neue_core::ai::providers::{model_names, providers};
use neue_core::kotlin;
use neue_core::stored::generated::AiConnection;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::{Crews, REVIEW, does};
use crate::ai::{AiState, feedback};
use crate::library::written_day;
use crate::shell::{App, Held};

/// What everything of the block's to press begins with.
pub const OWN: &str = "ai:crew:";
const STOP_ALL: &str = "ai:crew:stop";
/// What an action on a task begins with, then its id.
const STOP: &str = "ai:crew:stop:";
const GO_ON: &str = "ai:crew:on:";
/// What an answer to a question begins with, then the question's id.
const YES: &str = "ai:crew:yes:";
const NO: &str = "ai:crew:no:";
/// All of what one is about shown, where it is cut, or less of it again.
const WHOLE: &str = "ai:crew:whole:";
/// What an action on a write begins with, then its number.
const KEEP: &str = "ai:crew:keep:";
/// Between a write and the conversation it is of, where that is not the one on screen.
const OF: &str = "@";
const UNDO: &str = "ai:crew:undo:";
const TAP: &str = "ai:crew:good:";
const NOT: &str = "ai:crew:bad:";

/// How many of the swarms that were cleared are told of, the last ones.
const CLEARED: usize = 5;

/// `"%,d".format(n)`.
fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// `budgetLine`: the words of a budget, and how much of it is used.
fn budget(budget: &RunBudget, used: Option<f64>) -> String {
    let words = budget.words();
    match used {
        _ if budget.sanitised().kind == NONE => "No budget set.".to_string(),
        None => format!("Budget {words}: cannot be measured."),
        Some(used) => {
            let near = if used >= ASK_AT { " \u{2014} near its end." } else { "." };
            format!("Budget {words}: {:.0} % used{near}", (used * 100.0).trunc().min(999.0))
        }
    }
}

/// `taskOn`: the connection a task runs on, by its lane, and the model that answered; none for a lane of the app's own.
fn on(connections: &[AiConnection], t: &TaskView) -> Option<String> {
    let id = t.lane.split_once(':').map(|(_, id)| id).filter(|id| !id.is_empty())?;
    let c = connections.iter().find(|c| c.id == id)?;
    let own = || providers::by_id(Some(&c.provider)).map_or(c.provider.as_str(), |p| p.label);
    let named = if kotlin::is_blank(&c.label) { own() } else { &c.label };
    let model = [&t.served, &t.model, &c.model].into_iter().find(|m| !kotlin::is_blank(m));
    let model = model.map(|model| format!(" \u{b7} {}", model_names::short_label(model, &c.provider)));
    Some(format!("on {named}{}", model.unwrap_or_default()))
}

/// A task's line: what it is, how it stands, where it runs, and its latest words.
fn line(connections: &[AiConnection], t: &TaskView) -> String {
    let mut line = format!("{} \u{b7} {}", t.role, t.state.word());
    let latest = if t.state.ended() { &t.why } else { &t.progress };
    for more in on(connections, t).iter().chain((!kotlin::is_blank(latest)).then_some(latest)) {
        line.push_str(" \u{b7} ");
        line.push_str(more);
    }
    line
}

/// What a write changed, in words.
fn changed(w: &CrewWrite) -> String {
    match w.kind.as_str() {
        MEMORY => format!("{} added, {} removed", w.added.len(), w.removed.len()),
        PLAYBOOK => {
            let ids: Vec<&str> = w.entries.iter().map(|e| e.id.as_str()).collect();
            let many = if ids.len() == 1 { "entry" } else { "entries" };
            format!("{} {many}: {}", ids.len(), ids.join(", "))
        }
        BOOK => {
            let chapters = crew_review::chapters(w).join(", ");
            if chapters.is_empty() { "the guide's front".to_string() } else { chapters }
        }
        _ => "changed".to_string(),
    }
}

/// What is said once a swarm's agents are done and the answer they work for broke off (LATER 50): it is never asked for by itself.
pub(in crate::ai) const REPORTS_WAIT: &str =
    "The agents are done, but the answer broke off before their reports were read.";

/// The block, for the conversation on screen.
pub struct Block<'a> {
    kit: &'a Kit,
    app: &'a App,
    crews: &'a Crews,
    conversation: &'a str,
}

impl<'a> Block<'a> {
    /// The crew of `conversation`, when it has started agents.
    pub(in crate::ai) fn of(kit: &'a Kit, app: &'a App, conversation: &'a str) -> Option<Self> {
        let crews = app.held::<Crews>().filter(|crews| crews.engine.is_some())?;
        Some(Block { kit, app, crews, conversation })
    }

    /// Whether anything of it is to be shown: its agents, or what waits for the person's Keep or Undo, which waits though the swarm is
    /// over, is not open here or had no agent (B1463).
    pub(in crate::ai) fn stands(&self) -> bool {
        self.crews.shown.is_some() || self.crews.read.writes.iter().any(CrewWrite::pending)
    }

    /// Whether the crew's root is carried on by itself, as its profile has it.
    pub(in crate::ai) fn carries_on(&self) -> bool {
        let resumes = |crew: &CrewSnapshot| crew.profile.as_ref().is_some_and(|profile| profile.sanitised().resume);
        // Asked of the crews themselves: what is shown of them comes a moment later.
        let crew = self.crews.engine.as_ref().and_then(|engine| engine.shown(self.conversation));
        crew.is_some_and(|crew| !crew.over && resumes(&crew))
    }

    /// Whether every agent of it is done, with nobody left to read what they report: asked where its root was cut off and is not
    /// carried on by itself.
    pub(in crate::ai) fn reports_wait(&self) -> bool {
        let ended = |t: &TaskView| t.state.ended() && !(t.state == TaskState::Stopped && t.resumable);
        self.crews.shown.as_ref().is_some_and(|crew| !crew.tasks.is_empty() && crew.tasks.iter().all(ended))
    }

    /// What its *Stop* does: the answer with its agents while there is one under way or about to go on, else the agents alone.
    fn stops(&self) -> String {
        let answers = self.app.held::<AiState>().is_some_and(|ai| ai.answers_in(self.conversation));
        if answers || self.crews.waits.is_some() {
            format!("Stop {} and the agents", crate::tools::name(self.app))
        } else {
            "Stop the agents".to_string()
        }
    }

    fn space(&self, units: i32) -> i32 {
        self.kit.px((tokens().grid.unit * units) as f32)
    }

    fn apart(&self, between: f32, parts: Vec<Node>) -> Node {
        let around = self.space(2);
        Node::column(self.kit.px(between), Bias::START, parts)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, around, 0, around)])
    }

    fn does(&self, words: &str, press: String) -> Node {
        self.kit.action(words, ActionStyle::default()).pressing(Press::new(press))
    }

    /// `words` on `most` lines at the most.
    fn cut(&self, words: &str, quiet: bool, most: usize) -> Node {
        let colour = if quiet { self.kit.colors.quiet } else { self.kit.colors.ink };
        self.kit.nu_text(words, Role::Text, colour, Some(most), TextAlign::Left)
    }

    /// `CrewBlock`.
    pub(in crate::ai) fn draw(&self) -> Node {
        let Some(crew) = &self.crews.shown else { return self.review().unwrap_or_else(Node::space) };
        let kit = self.kit;
        let working = crew.active().count();
        let head = kit.label(&format!("Agents \u{b7} {working} working of {}", crew.tasks.len()), false);
        let mut head = vec![head.weighted(1.0, true)];
        if working > 0 || self.crews.waits.is_some() {
            head.push(self.does(&self.stops(), STOP_ALL.to_string()));
        }
        let mut parts = vec![Node::row(0, Bias::CENTER, head).with(Modifier::FillMaxWidth)];
        if let Some(at) = self.crews.waits {
            parts.push(kit.words(&crew_carry_on::waits(&self.app.clock(at)), false, true));
        }
        parts.extend(crew.tasks.iter().map(|t| self.task(t)));
        let used = crew.spent.read() + crew.spent.output;
        if used > 0 {
            parts.push(kit.words(&format!("{} tokens", grouped(used)), false, true));
        }
        parts.extend(self.crews.cut_off.as_ref().map(|words| kit.words(words, false, true)));
        if let Some(p) = &crew.profile {
            let budget = if crew.over {
                let none = p.budget.sanitised().kind == NONE;
                let was = if none { "No budget set".to_string() } else { format!("Budget {}", p.budget.words()) };
                format!("{was}. It has ended.")
            } else {
                budget(&p.budget, self.crews.used)
            };
            let words = format!("'{}' \u{b7} {budget}", p.name);
            parts.push(kit.words(&words, false, false));
        }
        parts.extend(crew.asking.as_ref().map(|asks| kit.words(asks, true, false)));
        let asks = self.crews.tray.iter().filter(|row| row.conversation == self.conversation);
        parts.extend(asks.map(|row| {
            let mut own = vec![kit.words(&format!("{} asks: {}", row.who, row.title), true, false)];
            let whole = self.app.held::<Whole>().is_some_and(|w| w.0.contains(&row.id)) && !row.whole.is_empty();
            let said = if whole { &row.whole } else { &row.detail };
            if !kotlin::is_blank(said) {
                own.push(kit.words(said, false, false));
            }
            if !row.whole.is_empty() {
                // A yes is to all of it, so all of it can be read here.
                let words = if whole { "Show less" } else { "Show all" };
                let all = self.does(words, format!("{WHOLE}{}", row.id)).outside(vec![kit.flush_start()]);
                own.push(Node::row(0, Bias::CENTER, vec![all]));
            }
            let yes = self.does("Yes", format!("{YES}{}", row.id)).outside(vec![kit.flush_start()]);
            own.push(Node::row(0, Bias::CENTER, vec![yes, self.does("No", format!("{NO}{}", row.id))]));
            self.apart(2.0, own)
        }));
        parts.extend(self.review());
        if let Some(limit) = &crew.limit {
            let after = crew.overrun.read() + crew.overrun.output;
            let more =
                if after > 0 { format!(" The reports took {} tokens more.", grouped(after)) } else { String::new() };
            parts.push(kit.words(&format!("{limit}{more}"), false, false));
        }
        self.apart(4.0, parts)
    }

    fn task(&self, t: &TaskView) -> Node {
        let connections = &self.app.settings().ai.connections;
        let takes_up = t.state == TaskState::Stopped && t.resumable;
        let session = self.app.held::<AiState>().and_then(AiState::session).filter(|s| s.id == self.conversation);
        let held = session.and_then(|s| s.connection.as_deref()).filter(|_| takes_up);
        let left = crew_rules::left_behind(held, connections);
        let said = line(connections, t) + &left.map(|why| format!(" \u{b7} {why}")).unwrap_or_default();
        let words = self.cut(&said, t.state.ended(), if left.is_none() { 2 } else { 4 });
        let mut row = vec![self.kit.label(&t.id, true), words.weighted(1.0, true)];
        if !t.state.ended() {
            row.push(self.does("Stop", format!("{STOP}{}", t.id)));
        }
        if takes_up && left.is_none() {
            row.push(self.does("Go on", format!("{GO_ON}{}", t.id)));
        }
        Node::row(self.kit.px(8.0), Bias::CENTER, row).with(Modifier::FillMaxWidth)
    }

    /// `CrewReviewRows`: what waits for the person, by task, each write with its own Keep and Undo.
    fn review(&self) -> Option<Node> {
        self.review_of(&self.crews.read.writes, "")
    }

    /// The same of a deleted conversation's, which each press names.
    pub(in crate::ai) fn left(&self, all: &[CrewWrite]) -> Node {
        self.review_of(all, &format!("{OF}{}", self.conversation)).unwrap_or_else(Node::space)
    }

    fn review_of(&self, all: &[CrewWrite], of: &str) -> Option<Node> {
        let waiting: Vec<CrewWrite> = all.iter().filter(|w| w.pending()).cloned().collect();
        let rates = crew_review::keep_rate(all);
        let proved: Vec<&CrewWrite> = all.iter().filter(|w| proven_alone::proved(w)).collect();
        if waiting.is_empty() && rates.is_empty() && proved.is_empty() {
            return None;
        }
        let kit = self.kit;
        let mut parts = vec![kit.label(&format!("What the agents wrote \u{b7} {} to review", waiting.len()), false)];
        for (task, writes) in crew_review::by_task(&waiting) {
            let role = writes.first().map_or("", |w| w.role.as_str());
            parts.push(kit.label(&format!("{task} \u{b7} {role}"), true));
            parts.extend(writes.into_iter().map(|w| self.write(w, of)));
        }
        // Nobody was asked about these: each is here to be read, and taken back.
        if !proved.is_empty() {
            parts.push(kit.label("Kept by the app itself", true));
            parts.extend(proved.into_iter().map(|w| {
                let words = format!("{} \u{2014} {} {}", w.resource, w.added.join(" "), w.why);
                let undo = Node::row(0, Bias::CENTER, vec![self.does("Undo", format!("{UNDO}{}{of}", w.n))]);
                let undo = undo.outside(vec![kit.flush_start()]);
                Node::column(0, Bias::START, vec![kit.words(&words, false, false), undo]).with(Modifier::FillMaxWidth)
            }));
        }
        if !rates.is_empty() {
            let of = |(role, (kept, all)): &(String, (usize, usize))| format!("{role}s {kept} of {all}");
            let words = rates.iter().map(of).collect::<Vec<_>>().join(", ");
            parts.push(kit.words(&format!("Kept: {words}"), false, true));
        }
        Some(self.apart(4.0, parts))
    }

    fn write(&self, w: &CrewWrite, whose: &str) -> Node {
        let mark = if w.tainted() {
            format!(" {} \u{2014} it waits for your Keep.", routes::capital(&taint::words(&w.outside)))
        } else {
            String::new()
        };
        // Whole, where Kotlin cuts it at four lines: what is kept or taken back is read first.
        let words = format!("{} \u{2014} {}. {}{mark}", w.resource, changed(w), w.words);
        let words = self.kit.words(&words, false, false);
        let ways = [("Keep", KEEP), ("Undo", UNDO), ("Good", TAP), ("Not good", NOT)];
        let ways = ways.map(|(says, of)| self.does(says, format!("{of}{}{whose}", w.n)));
        let ways = Node::row(0, Bias::CENTER, ways.into()).outside(vec![self.kit.flush_start()]);
        Node::column(0, Bias::START, vec![words, ways]).with(Modifier::FillMaxWidth)
    }

    /// Its crews that were cleared, a line each, and `CrewElsewhere`: its finished crews from another device, as history: nothing of them is resumed, reviewed or read by Ai.
    pub(in crate::ai) fn elsewhere(&self) -> Node {
        let (all, cleared) = (&self.crews.read.elsewhere, &self.crews.read.cleared);
        let mut parts = Vec::new();
        if !cleared.is_empty() {
            parts.push(self.kit.label("Earlier swarms \u{b7} cleared after 30 days", false));
        }
        for crew in &cleared[cleared.len().saturating_sub(CLEARED)..] {
            let words = crew_clearing::words(crew, &written_day(self.app, crew.ended));
            parts.push(self.kit.words(&words, false, false));
        }
        if !all.is_empty() {
            parts.push(self.kit.label("Agents on another device \u{b7} history, read-only", false));
        }
        if parts.is_empty() {
            return Node::space();
        }
        for t in all.iter().flat_map(|history: &CrewHistory| &history.tasks) {
            let mut words = format!("{} \u{b7} {} \u{b7} {}", t.id, t.role, t.state);
            if !kotlin::is_blank(&t.why) {
                words.push_str(&format!(" \u{b7} {}", t.why));
            }
            parts.push(self.kit.words(&words, false, false));
            if !kotlin::is_blank(&t.report) {
                parts.push(self.cut(&t.report, false, 4));
            }
        }
        self.apart(4.0, parts)
    }
}

/// The questions whose detail the person has asked to see whole.
#[derive(Default)]
struct Whole(HashSet<String>);

impl Held for Whole {
    fn make(_: &App) -> Self {
        Self::default()
    }
}

/// The write `n` of `conversation` taken back, as its Undo in the block does it: for the page of a night, whose Undo is this one.
pub(crate) fn undoes(app: &mut App, conversation: &str, n: i32) {
    let conversation = conversation.to_string();
    does(app, REVIEW, move |engine| engine.undo(&conversation, n).err());
}

/// A press on something of the block's, by its name. Whether it was one.
pub(in crate::ai) fn chose(app: &mut App, name: &str) -> bool {
    if !name.starts_with(OWN) {
        return false;
    }
    let (name, whose) = name.split_once(OF).map_or((name, None), |(name, whose)| (name, Some(whose.to_string())));
    let on = || app.held::<crate::ai::AiState>().and_then(|ai| Some(ai.session()?.id.clone()));
    let Some(conversation) = whose.or_else(on) else { return true };
    let Some(engine) = super::engine(app) else { return true };
    let number = |of: &str| name.strip_prefix(of).and_then(|n| n.parse::<i32>().ok());
    if name == STOP_ALL {
        // The answer first, which would only start others in their place.
        crate::ai::hands::stops_on(app, &conversation);
        engine.stop(&conversation);
    } else if let Some(task) = name.strip_prefix(STOP) {
        engine.cancel(&conversation, task);
    } else if let Some(task) = name.strip_prefix(GO_ON) {
        let task = task.to_string();
        does(app, "ai-crew-on", move |engine| engine.resume(&conversation, &task));
    } else if let Some(question) = name.strip_prefix(WHOLE) {
        app.with(|whole: &mut Whole, _| {
            if !whole.0.remove(question) {
                whole.0.insert(question.to_string());
            }
        });
    } else if let Some(question) = name.strip_prefix(YES) {
        engine.reply(question, true);
    } else if let Some(question) = name.strip_prefix(NO) {
        engine.reply(question, false);
    } else if let Some(n) = number(KEEP) {
        does(app, REVIEW, move |engine| engine.keep(&conversation, n).err());
    } else if let Some(n) = number(UNDO) {
        undoes(app, &conversation, n);
    } else if let Some((n, kind, says)) = [(TAP, GOOD, "good"), (NOT, NOT_GOOD, "not good")]
        .into_iter()
        .find_map(|(of, kind, says)| Some((number(of)?, kind, says)))
    {
        let kept = app.folder.as_ref().is_some_and(|root| feedback::tap(root, taps::crew(&conversation, n), kind));
        app.note(if kept {
            format!("Marked {says}: the loop is graded by it.")
        } else {
            "That could not be marked.".to_string()
        });
    }
    true
}
