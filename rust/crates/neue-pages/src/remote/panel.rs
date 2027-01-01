//! The phone's view of its desk (`RemotePanel.kt`): the crews as the desk folds them, each with its Stop; the questions that
//! wait, answered yes, no or assume; the changes that wait for a Keep; a start under a profile saved on the desk; and the
//! schedules. With no line to the desk the same goes as signed letters through sync.
//!
//! Every yes goes through the phone's own prompt first. What is signed is what is drawn: a press answers the feed the dialog
//! last drew ([`YourDesk::shown`]), and is called by the print of what it is on, so one that began on a question never ends
//! on another that came in its place, nor on the same one in other words.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use neue_core::ai::crew::crew_fold::TaskState;
use neue_core::ai::crew::crew_form::MAX_MINUTES;
use neue_core::ai::crew::schedules;
use neue_core::ai::feedback;
use neue_core::ai::questions::asking::ANSWER;
use neue_core::ai::questions::telling;
use neue_core::ai::remote::remote_feed::{Ask, Crew, Profile, Question, RemoteFeed, Sched};
use neue_core::ai::remote::remote_messages::{
    self as messages, Answer, Decide, Feedback, RemoteMessage, Review, Schedule, Start, Stop,
};
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::swarm::Swarm;
use super::{Letters, Live, Phone};
use crate::desk::Input;
use crate::library::now;
use crate::pages::duel::ai_name;
use crate::parts::{self, Writing, Wrote, figures};
use crate::shell::{After, App, Dialog, Drawn, Field, Menu, Row, Waker};
use crate::tray::dialog;
use crate::work::{Came, Work};

const TITLE: &str = "Your desk";
const CLOSE: &str = "desk:close";
const AGAIN: &str = "desk:again";
const PROFILE: &str = "desk:profile";
const BRIEF: &str = "desk:brief";
const MINUTES: &str = "desk:minutes";
const INSIDE: &str = "desk:inside";
const START: &str = "desk:start";
/// The person's own words with an answer to a question of the tray, and the next one of them.
const WHY: &str = "desk:why";
const NEXT: &str = "desk:ask-next";
const OPENS: &str = "desk:ask-open:";
const SINGLY: &str = "desk:ask-singly";
const YES_ALL: &str = "You said yes to all of it.";
const NO_ALL: &str = "You said no to all of it.";
/// Said of what would go nowhere: with no line, only a sync carries what is signed here (B1645).
const UNSENT: &str = "Your desk is not reached, and sync is off on this phone: nothing was sent. Try again.";
/// Said on an item too long to show whole on the phone: it is never signed from here.
const TOO_LONG: &str = "Too long for the phone: open it on the desk.";

/// A message, and what the owner's prompt says of what it is about.
pub(super) type Asks = (RemoteMessage, String);

/// The phone's part in a line that is watched: let go of when the dialog goes, however it goes.
struct Watched(Arc<dyn Phone>, Rc<Cell<bool>>);

impl Drop for Watched {
    fn drop(&mut self) {
        self.1.set(false);
        self.0.closed();
    }
}

/// `RemotePanel`.
pub(crate) struct YourDesk {
    phone: Watched,
    waker: Waker,
    live: Live,
    letters: Letters,
    calling: Option<Work<()>>,
    /// Whether what is on its way was a letter written for sync.
    sending: Option<Work<bool>>,
    reading: Option<Work<Letters>>,
    /// The syncs there were when it last read.
    syncs: u64,
    /// The profile a start is under, once one was chosen.
    profile: Rc<RefCell<Option<Profile>>>,
    /// Its minutes, while they are other than its own.
    minutes: Rc<RefCell<Option<String>>>,
    brief: String,
    inside_only: bool,
    /// The person's words with their next yes or no.
    why: String,
    /// The tray's question on show, by its deck and id, once one was drawn: it stays until the person asks for the next, whatever comes meanwhile.
    asked: RefCell<Option<(String, String)>>,
    /// Whether they want those singly that their desk asks at once, and which of a list they opened.
    singly: bool,
    opened: Vec<String>,
    /// It as it was last drawn while it waited: it stands so after the answer too.
    drawn: RefCell<Option<(String, Ask)>>,
    /// What they said to it, once it was sent.
    told: Option<bool>,
    /// What they have sent an answer to, each by its print: their desk may show it for a while yet.
    sent: Vec<String>,
    writing: Option<Writing>,
    swarm: Swarm,
    /// Something was pressed that nothing here could have carried to the desk.
    unsent: bool,
}

/// The dialog opened, and the desk called.
pub fn open(app: &mut App) {
    let Some(phone) = super::phone(app) else { return };
    if !app.settings().ai.enabled {
        return;
    }
    let open = app.with(|remote: &mut super::Remote, _| Rc::clone(&remote.open));
    open.set(true);
    phone.watched();
    let mut desk = YourDesk {
        live: phone.live(),
        phone: Watched(phone, open),
        waker: app.waker.clone(),
        letters: Letters::default(),
        calling: None,
        sending: None,
        reading: None,
        syncs: super::held(app).map_or(0, |remote| remote.syncs),
        profile: Rc::default(),
        minutes: Rc::default(),
        brief: String::new(),
        inside_only: false,
        why: String::new(),
        asked: RefCell::default(),
        singly: false,
        opened: Vec::new(),
        drawn: RefCell::default(),
        told: None,
        sent: Vec::new(),
        writing: None,
        swarm: Swarm::default(),
        unsent: false,
    };
    desk.read();
    if !desk.live.connected {
        desk.call();
    }
    app.open_dialog(desk);
}

/// Something of a conversation's, in a press's name.
fn within(conversation: &str, of: &str) -> String {
    format!("{conversation}/{of}")
}

/// The first `most` characters as Kotlin counts them.
fn first(text: &str, most: usize) -> String {
    let mut room = most;
    let fits = |c: &char| {
        let takes = c.len_utf16();
        let goes = takes <= room;
        room = if goes { room - takes } else { 0 };
        goes
    };
    text.chars().take_while(fits).collect()
}

/// What a work told, if anything, and whether it is over.
fn heard<T: Send + 'static>(work: &mut Option<Work<T>>, mut told: impl FnMut(Result<T, String>)) -> bool {
    let mut any = false;
    while let Some(came) = work.as_ref().and_then(Work::next) {
        any = true;
        match came {
            Came::Found(found) => told(Ok(found)),
            Came::Died(why) => told(Err(why)),
            Came::Over => *work = None,
        }
    }
    any
}

impl YourDesk {
    /// The feed on show: the line's, else the one its desk last wrote through sync.
    fn shown(&self) -> Option<&RemoteFeed> {
        self.live.feed.as_ref().or(self.letters.feed.as_ref())
    }

    fn busy(&self) -> bool {
        self.live.busy || self.sending.is_some()
    }

    fn call(&mut self) {
        if self.calling.is_none() {
            let phone = Arc::clone(&self.phone.0);
            let begun = Work::begin("calling the desk", self.waker.clone(), move |_, tell| {
                phone.connect();
                tell.say(());
            });
            self.calling = self.begun(begun);
        }
    }

    /// What sync last brought, read off the window's thread; nothing while the line is there.
    fn read(&mut self) {
        if self.live.connected {
            (self.letters, self.reading) = (Letters::default(), None);
            return;
        }
        let phone = Arc::clone(&self.phone.0);
        let begun = Work::begin("reading the desk's letters", self.waker.clone(), move |_, tell| {
            tell.say(phone.letters());
        });
        self.reading = self.begun(begun);
    }

    fn begun<T>(&mut self, begun: Result<Work<T>, String>) -> Option<Work<T>> {
        begun.map_err(|why| self.letters.problem = Some(why)).ok()
    }

    /// One message sent, by the line or as a letter; one at a time.
    fn send(&mut self, (message, asked): Asks) {
        if self.busy() {
            return;
        }
        let (phone, connected) = (Arc::clone(&self.phone.0), self.live.connected);
        let begun = Work::begin("a message to the desk", self.waker.clone(), move |_, tell| {
            if connected {
                phone.send(&message, now(), &asked);
            }
            tell.say(!connected && phone.send_by_sync(&message, now(), &asked));
        });
        self.sending = self.begun(begun);
    }

    /// The profile a start is under: the one chosen, else the desk's first.
    fn profile(&self) -> Option<Profile> {
        self.profile.borrow().clone().or_else(|| self.shown()?.profiles.first().cloned())
    }

    fn minutes(&self) -> String {
        let own = || self.profile().map(|p| p.minutes.to_string()).unwrap_or_default();
        self.minutes.borrow().clone().unwrap_or_else(own)
    }

    /// Why nothing can be started yet, or its minutes.
    fn start_minutes(&self) -> Result<i32, String> {
        if kotlin::is_blank(&self.brief) {
            return Err("Say what to do.".into());
        }
        let minutes = kotlin::to_int_or_null(&self.minutes()).filter(|m| (1..=MAX_MINUTES).contains(m));
        minutes.ok_or_else(|| format!("Between 1 and {MAX_MINUTES} minutes."))
    }

    /// The message the press called `name` asks for, of what is on show.
    fn asks(&self, name: &str) -> Option<Asks> {
        let feed = self.shown()?;
        let (what, at) = name.strip_prefix("desk:")?.split_once(':').unwrap_or_default();
        let answer = |reply: &str| {
            let q = feed.questions.iter().find(|q| messages::print_question(q) == at)?;
            let signed = reply == messages::YES;
            let print = if signed { messages::print_question(q) } else { String::new() };
            let (conversation, question) = (q.conversation.clone(), q.id.clone());
            let answer = Answer { conversation, question, reply: reply.into(), approval: None, print };
            Some((RemoteMessage::Answer(answer), if signed { q.title.clone() } else { String::new() }))
        };
        let review = |keep: Option<bool>, kind: &str| {
            let r = feed.reviews.iter().find(|r| messages::print_change(r) == at)?;
            let (conversation, change, print) = (r.conversation.clone(), r.n.clone(), messages::print_change(r));
            let message = if let Some(keep) = keep {
                RemoteMessage::Review(Review { conversation, change, keep, approval: None, print })
            } else {
                let kind = kind.to_string();
                RemoteMessage::Feedback(Feedback { conversation, change, kind, approval: None, print })
            };
            Some((message, format!("{}, {}", r.on, r.summary)))
        };
        let schedule = |op: &str| {
            let s = feed
                .schedules
                .iter()
                .find(|s| s.schedule.as_ref().is_some_and(|whole| schedules::print(whole) == at))?;
            let whole = s.schedule.as_ref()?;
            let asked = if op == "confirm" { schedules::card(whole) } else { String::new() };
            let (id, op, print) = (s.id.clone(), op.to_string(), schedules::print(whole));
            Some((RemoteMessage::Schedule(Schedule { id, op, print, approval: None }), asked))
        };
        let decide = |yes: bool| {
            let all = asked_of(feed, self.singly);
            let a = all.into_iter().find(|a| telling::print_ask(a).as_deref() == Some(at))?;
            if let Some(list) = telling::listed(a) {
                // What speaks against any of them first: a prompt has room for so much.
                let con = |a: &Ask| {
                    let all = a.question.iter().flat_map(|q| &q.con);
                    all.map(|p| format!("{}: {}", a.title, dialog::against(p))).collect::<Vec<_>>()
                };
                let names = a.parts.iter().map(|a| a.title.clone());
                let head = [a.title.clone(), a.change.clone()].into_iter();
                let asked: Vec<String> = head.chain(a.parts.iter().flat_map(con)).chain(names).collect();
                let (deck, id, why) =
                    (a.deck.clone(), telling::SEVERAL.to_string(), kotlin::trim(&self.why).to_string());
                let parts = list.iter().map(|(id, print)| format!("{id}/{print}")).collect();
                let decide = Decide { deck, id, yes, why, print: at.into(), approval: None, parts };
                return Some((RemoteMessage::Decide(decide), asked.join("\n")));
            }
            let q = a.question.as_ref()?;
            let (deck, id, why) = (a.deck.clone(), q.id.clone(), kotlin::trim(&self.why).to_string());
            // The owner reads what they sign once more, the change as their desk reads it with it.
            let asked = [q.claim.as_str(), &q.changes, &a.change].map(kotlin::trim).into_iter();
            let asked = asked.filter(|words| !words.is_empty()).collect::<Vec<_>>().join("\n");
            let parts = Vec::new();
            Some((RemoteMessage::Decide(Decide { deck, id, yes, why, print: at.into(), approval: None, parts }), asked))
        };
        match what {
            "ask-yes" => decide(true),
            "ask-no" => decide(false),
            "no" => answer(messages::NO),
            "assume" => answer(messages::ASSUME),
            "yes" => answer(messages::YES),
            "undo" => review(Some(false), ""),
            "keep" => review(Some(true), ""),
            "good" => review(None, feedback::GOOD),
            "not-good" => review(None, feedback::NOT_GOOD),
            "pause" | "resume" | "confirm" => schedule(what),
            "stop" => {
                let whole =
                    feed.crews.iter().find(|c| c.conversation == at).map(|c| (c.conversation.clone(), String::new()));
                let one = || {
                    let mut all = feed.crews.iter().flat_map(|c| c.tasks.iter().map(move |t| (c, t)));
                    let (c, t) = all.find(|(c, t)| within(&c.conversation, &t.id) == at)?;
                    Some((c.conversation.clone(), t.id.clone()))
                };
                let (conversation, task) = whole.or_else(one)?;
                Some((RemoteMessage::Stop(Stop { conversation, task }), String::new()))
            }
            _ => None,
        }
    }

    fn start(&mut self) {
        let (Some(profile), Ok(minutes), Some(feed)) = (self.profile(), self.start_minutes(), self.shown()) else {
            return;
        };
        let start = Start {
            profile: profile.name,
            brief: kotlin::trim(&self.brief).to_string(),
            minutes,
            approval: None,
            deck: feed.deck.clone(),
            deck_name: feed.deck_name.clone(),
            inside_only: self.inside_only,
        };
        self.brief = String::new();
        self.send((RemoteMessage::Start(start), String::new()));
    }

    /// The words of the field that has the keys taken in.
    fn wrote(&mut self, input: &Input<'_>) -> bool {
        let Some(writing) = &mut self.writing else { return false };
        match writing.takes(input) {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => self.writing = None,
            Wrote::Changed => {
                let said = writing.field.text().to_string();
                match writing.name.as_str() {
                    BRIEF => {
                        self.brief = first(&said, messages::MOST / 2);
                        writing.kept(self.brief.clone());
                    }
                    MINUTES => {
                        let kept = figures(&said, 4);
                        writing.kept(kept.clone());
                        *self.minutes.borrow_mut() = Some(kept);
                    }
                    WHY => {
                        self.why = first(&said, ANSWER);
                        writing.kept(self.why.clone());
                    }
                    name => self.swarm.wrote(name, &said),
                }
            }
        }
        true
    }
}

/// How the panel's parts are drawn.
pub(super) struct Pen<'a> {
    pub kit: &'a Kit,
    pub busy: bool,
    pub writing: Option<&'a Writing>,
}

impl Pen<'_> {
    pub fn words(&self, words: &str) -> Node {
        self.kit.words(words, false, false)
    }

    pub fn quiet(&self, words: &str) -> Node {
        self.kit.words(words, false, true)
    }

    pub fn medium(&self, words: &str) -> Node {
        self.kit.words(words, true, false)
    }

    /// Words of `most` lines at most.
    pub fn clipped(&self, words: &str, most: usize, role: Role, quiet: bool) -> Node {
        let colour = if quiet { self.kit.colors.quiet } else { self.kit.colors.ink };
        self.kit.nu_text(words, role, colour, Some(most), TextAlign::Left)
    }

    /// An action: none while a message is on its way, or for `why`.
    pub fn action(&self, name: &str, words: &str, style: ActionStyle, why: Option<&str>) -> Node {
        let off = self.busy || why.is_some();
        let press = Press::new(name).unless(off, why);
        self.kit.action(words, ActionStyle { disabled: off, ..style }).pressing(press)
    }

    pub fn does(&self, name: &str, words: &str) -> Node {
        self.action(name, words, ActionStyle::default(), None)
    }

    pub fn primary(&self, name: &str, words: &str) -> Node {
        self.action(name, words, ActionStyle { primary: true, ..ActionStyle::default() }, None)
    }

    /// Actions on the line under their words, wrapping, the first word at the edge.
    pub fn line(&self, actions: Vec<Node>) -> Node {
        Node::flow(0, Along::Start, 0, actions).outside(vec![self.kit.flush_start()])
    }

    /// A part of the form: its label over what it holds.
    pub fn labelled(&self, label: &str, inside: Vec<Node>) -> Node {
        let mut parts = vec![self.kit.label(label, false)];
        parts.extend(inside);
        Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth)
    }

    /// One item of a part, a unit from its neighbours.
    pub fn item(&self, inside: Vec<Node>) -> Node {
        let unit = self.kit.px(tokens().grid.unit as f32);
        Node::column(0, Bias::START, inside).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, unit, 0, unit)])
    }

    pub fn field(&self, name: &str, label: &str, value: &str, placeholder: &str) -> Node {
        let (said, caret) = parts::written(self.writing, name, value);
        let field = self.kit.field_typed(said, Some(label), placeholder, caret, None);
        field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(name))]).named(name)
    }
}

/// What the desk asks: each list of several as one, or its parts `singly`.
fn asked_of(feed: &RemoteFeed, singly: bool) -> Vec<&Ask> {
    let one = |a: &'_ Ask| singly && !a.parts.is_empty();
    feed.asks.iter().flat_map(|a| if one(a) { a.parts.iter().collect() } else { vec![a] }).collect()
}

/// Which question it is, whatever has come to it.
fn key(a: &Ask) -> (String, String) {
    // A list by the first in it: the others may be answered at the desk meanwhile.
    let first = a.parts.first().unwrap_or(a).question.as_ref();
    let id = first.map_or(&a.title, |q| &q.id);
    (a.deck.clone(), if a.parts.is_empty() { id.clone() } else { format!("{}{id}", telling::SEVERAL) })
}

fn questions(pen: &Pen<'_>, feed: &RemoteFeed) -> Option<Node> {
    let item = |q: &Question| {
        let at = messages::print_question(q);
        // Shown whole, and the print worked out here from what is shown: never the desk's word for it.
        let mut parts = vec![pen.medium(&q.title)];
        if q.too_long {
            parts.push(pen.quiet(TOO_LONG));
        } else {
            if !kotlin::is_blank(&q.detail) {
                parts.push(pen.words(&q.detail));
            }
            parts.push(pen.line(vec![
                pen.does(&format!("desk:no:{at}"), "No"),
                pen.does(&format!("desk:assume:{at}"), "Assume"),
                pen.primary(&format!("desk:yes:{at}"), "Yes"),
            ]));
        }
        pen.item(parts)
    };
    let items: Vec<Node> = feed.questions.iter().map(item).collect();
    (!items.is_empty()).then(|| pen.labelled("Waiting for you", items))
}

/// The crews' changes waiting for Keep: each read here and kept or undone one at a time. Nothing is kept by itself.
fn reviews(pen: &Pen<'_>, feed: &RemoteFeed) -> Option<Node> {
    if feed.reviews.is_empty() {
        return None;
    }
    let mut items = vec![pen.quiet("Each one signed after you unlock: nothing is kept by itself.")];
    for r in &feed.reviews {
        let at = messages::print_change(r);
        let mut parts = vec![pen.medium(&format!("{} \u{2014} {}", r.on, r.summary))];
        if r.too_long {
            parts.push(pen.quiet(TOO_LONG));
        } else {
            let read = if r.outside { " \u{b7} it read outside the app" } else { "" };
            parts.push(pen.quiet(&format!("{}{read}", r.who)));
            if !kotlin::is_blank(&r.words) {
                parts.push(pen.words(&r.words));
            }
            parts.push(pen.line(vec![
                pen.does(&format!("desk:undo:{at}"), "Undo"),
                pen.does(&format!("desk:good:{at}"), "Good"),
                pen.does(&format!("desk:not-good:{at}"), "Not good"),
                pen.primary(&format!("desk:keep:{at}"), "Keep"),
            ]));
        }
        items.push(pen.item(parts));
    }
    Some(pen.labelled("Changes waiting for your Keep", items))
}

/// A task's state by the word the desk sends for it.
fn state(word: &str) -> Option<TaskState> {
    let all = [
        TaskState::Queued,
        TaskState::Running,
        TaskState::Done,
        TaskState::Failed,
        TaskState::Cancelled,
        TaskState::Stopped,
    ];
    all.into_iter().find(|state| format!("{state:?}").eq_ignore_ascii_case(word))
}

fn crew(pen: &Pen<'_>, crew: &Crew) -> Node {
    let over = if crew.over { " \u{b7} over" } else { "" };
    let mut parts = vec![pen.medium(&format!("{}{over}", crew.title))];
    if !kotlin::is_blank(&crew.limit) {
        parts.push(pen.quiet(&crew.limit));
    }
    let flush = |action: Node| action.outside(vec![pen.kit.flush_start()]);
    for t in &crew.tasks {
        let state = state(&t.state);
        let mut words = format!("{} \u{b7} {}", t.role, state.map_or(&*t.state, |state| state.word()));
        if !kotlin::is_blank(&t.progress) {
            words.push_str(&format!(" \u{b7} {}", t.progress));
        }
        parts.push(pen.clipped(&words, 2, Role::Text, false));
        if !kotlin::is_blank(&t.report) {
            parts.push(pen.clipped(&t.report, 6, Role::Text, true));
        }
        if !crew.over && matches!(state, Some(TaskState::Running | TaskState::Queued)) {
            parts.push(flush(
                pen.does(&format!("desk:stop:{}", within(&crew.conversation, &t.id)), &format!("Stop this {}", t.role)),
            ));
        }
    }
    if !crew.over {
        parts.push(flush(pen.does(&format!("desk:stop:{}", crew.conversation), "Stop the swarm")));
    }
    pen.item(parts)
}

fn schedules_part(pen: &Pen<'_>, feed: &RemoteFeed) -> Option<Node> {
    let item = |s: &Sched| {
        let parts = match &s.schedule {
            _ if s.too_long => vec![pen.medium(&s.brief), pen.quiet(TOO_LONG)],
            // A desk that sent no schedule (an older one) offers nothing to sign.
            None => {
                let update = "Update Neue on your computer to act on this schedule from here.";
                vec![pen.medium(&s.brief), pen.quiet(update)]
            }
            Some(whole) => {
                let at = schedules::print(whole);
                let paused = if s.paused { " \u{b7} paused" } else { "" };
                let here = if s.runs_here { "" } else { " \u{b7} not confirmed on the desk" };
                let mut does = vec![if s.paused {
                    pen.does(&format!("desk:resume:{at}"), "Resume")
                } else {
                    pen.does(&format!("desk:pause:{at}"), "Pause")
                }];
                if !s.runs_here {
                    does.push(pen.primary(&format!("desk:confirm:{at}"), "Confirm"));
                }
                vec![
                    pen.medium(&whole.brief),
                    pen.words(&schedules::card(whole)),
                    pen.quiet(&format!("{}{paused}{here}", s.rhythm)),
                    pen.line(does),
                ]
            }
        };
        pen.item(parts)
    };
    let items: Vec<Node> = feed.schedules.iter().map(item).collect();
    (!items.is_empty()).then(|| pen.labelled("Schedules", items))
}

impl YourDesk {
    /// The tray's questions that wait for the person: not those that a letter of theirs is on its way to.
    fn asked<'a>(&self, feed: &'a RemoteFeed) -> Vec<&'a Ask> {
        let sent = |a: &Ask| telling::print_ask(a).is_some_and(|print| self.sent.contains(&print));
        asked_of(feed, self.singly).into_iter().filter(|a| !sent(a)).collect()
    }

    /// The tray, one question at a time: the run goes on meanwhile, so nothing here is in a hurry.
    fn asks_part(&self, pen: &Pen<'_>, name: &str, feed: &RemoteFeed) -> Option<Node> {
        let (all, on) = (self.asked(feed), self.asked.borrow().clone());
        let shown = |mut parts: Vec<Node>, does: Vec<Node>| {
            parts.push(pen.line(does));
            Some(pen.labelled(dialog::TITLE, vec![pen.item(parts)]))
        };
        let next = |words: &str| (!all.is_empty()).then(|| pen.does(NEXT, words));
        if self.told.is_some() {
            let drawn = self.drawn.borrow();
            let (place, a) = drawn.as_ref()?;
            let does = next("Another").into_iter().collect();
            let (parts, does) = self.one(pen, name, (place, a), does)?;
            return shown(parts, does);
        }
        let at = on.as_ref().map_or(Some(0), |on| all.iter().position(|a| key(a) == *on));
        let Some(at) = at else {
            return shown(vec![pen.words(dialog::GONE)], next("Next").into_iter().collect());
        };
        let a = *all.get(at)?;
        *self.asked.borrow_mut() = Some(key(a));
        let mut does: Vec<Node> = (all.len() > 1).then(|| pen.does(NEXT, "Another")).into_iter().collect();
        let left = all.len() + usize::try_from(feed.asks_more).unwrap_or(0);
        let place = if left == 1 { String::new() } else { format!(" \u{b7} {left} left") };
        let place = format!("{}{place}", a.deck_name);
        *self.drawn.borrow_mut() = Some((place.clone(), a.clone()));
        if let Some((parts, does)) = self.one(pen, name, (&place, a), std::mem::take(&mut does)) {
            return shown(parts, does);
        }
        shown(vec![pen.quiet(&place), pen.medium(&a.title), pen.quiet(TOO_LONG)], does)
    }

    /// A question whole, with what stands beneath it before its answer and after it, and what there is to press; none for one too long to show.
    fn one(
        &self,
        pen: &Pen<'_>,
        name: &str,
        (place, a): (&str, &Ask),
        mut does: Vec<Node>,
    ) -> Option<(Vec<Node>, Vec<Node>)> {
        // Worked out here from what is shown: never the desk's word for it.
        let print = telling::print_ask(a).filter(|_| !a.too_long)?;
        let gap = pen.kit.px((tokens().grid.unit * 2) as f32);
        let waits = self.told.is_none();
        let count = |n: i32| usize::try_from(n).unwrap_or(0);
        let head = telling::went_in(count(a.proved), count(a.over), (a.parts.len().max(1), !a.mixed));
        let head = head.map(|said| {
            pen.words(&format!(
                "{said} Undo for {} is on your desk.",
                if a.proved == 1 { "it".into() } else { format!("the {}", a.proved) }
            ))
        });
        let shown = if a.parts.is_empty() {
            dialog::question(pen.kit, name, a)
        } else {
            let mut shown = dialog::several(pen.kit, a, &self.opened, OPENS);
            shown.extend(waits.then(|| pen.does(SINGLY, "One by one")));
            shown
        };
        let all = Node::column(gap, Bias::START, head.into_iter().chain(shown).collect());
        let said = a.question.as_ref().map(|q| {
            let yes = dialog::yes(name, q);
            dialog::roomy(pen.kit, name, q, if self.told == Some(true) { &yes } else { "You said no." })
        });
        let several = a.question.is_none().then(|| pen.words(if self.told == Some(true) { YES_ALL } else { NO_ALL }));
        let over = Node::column(
            0,
            Bias::START,
            said.into_iter().chain(several).chain([pen.quiet("What came of it is said at the top.")]).collect(),
        );
        let field = pen.field(WHY, dialog::REASON, &self.why, "In your own words");
        let field =
            if waits { field } else { pen.kit.field_typed("", Some(dialog::REASON), "In your own words", None, None) };
        let parts = vec![
            pen.quiet(place),
            all.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, 0, 0, gap)]),
            dialog::beneath(waits, field, over),
        ];
        // Neither is the one to press: the app leans neither way. Answered, they stand where they stood and answer nothing.
        let why = (!waits).then_some("You have read no other yet.");
        does.push(pen.action(&format!("desk:ask-no:{print}"), "No", ActionStyle::default(), why));
        does.push(pen.action(&format!("desk:ask-yes:{print}"), "Yes", ActionStyle::default(), why));
        Some((parts, does))
    }

    /// The question after the one on show, or the first where that is not there any more.
    fn next_asked(&mut self) {
        // With a line to the desk what it shows is so now: one that was not taken after all, its owner's prompt closed for one, waits again.
        if self.live.connected && !self.busy() {
            self.sent.clear();
        }
        let next = self.shown().and_then(|feed| {
            let all = self.asked(feed);
            let on = self.asked.borrow().clone()?;
            let at = all.iter().position(|a| key(a) == on).map_or(0, |at| at + 1);
            all.get(at.checked_rem(all.len())?).map(|a| key(a))
        });
        (self.asked, self.told, self.why) = (RefCell::new(next), None, String::new());
    }

    fn start_part(&self, pen: &Pen<'_>, feed: &RemoteFeed) -> Option<Node> {
        let profile = self.profile().filter(|_| !feed.profiles.is_empty())?;
        let (kit, why) = (pen.kit, self.start_minutes().err());
        let on = if kotlin::is_blank(&feed.deck_name) {
            "No deck is open on your desk.".to_string()
        } else {
            format!("On {}, the deck open on your desk.", feed.deck_name)
        };
        let minutes = pen.field(MINUTES, "Minutes", &self.minutes(), "").outside(vec![Modifier::Width(kit.px(96.0))]);
        let primary = ActionStyle { primary: true, ..ActionStyle::default() };
        let start = pen.action(START, "Start the swarm", primary, why.as_deref());
        let inside = kit.toggle(self.inside_only, "Nothing from outside the app", true);
        let gap = kit.px((tokens().grid.unit * 2) as f32);
        let mut parts = vec![
            pen.quiet("Under a profile saved on your desk; what it may do is set there."),
            pen.words(&on),
            kit.choice_menu(&profile.name)
                .pressing(Press::new(PROFILE).caption("Profile"))
                .outside(vec![Modifier::Describes("Profile".into())])
                .named(PROFILE),
            pen.field(BRIEF, "What to do", &self.brief, ""),
            inside.pressing(Press::new(INSIDE)).outside(vec![kit.flush_start()]),
            Node::row(gap, Bias::END, vec![minutes, start]),
        ];
        parts.extend(why.map(|why| pen.quiet(&why)));
        Some(pen.labelled("Start a swarm", parts))
    }

    fn profiles(&self, at: (f32, f32)) -> Menu {
        let now = self.profile();
        let all = self.shown().map(|feed| feed.profiles.clone()).unwrap_or_default();
        let row = |p: Profile| {
            let (chosen, minutes) = (Rc::clone(&self.profile), Rc::clone(&self.minutes));
            let (key, label, is) = (p.name.clone(), p.name.clone(), now.as_ref() == Some(&p));
            let choose = move |_: &mut App| {
                // Its own minutes with it, as another profile is another start.
                if chosen.borrow().as_ref() != Some(&p) {
                    *minutes.borrow_mut() = None;
                }
                *chosen.borrow_mut() = Some(p.clone());
            };
            Row::new(key, label, choose).chosen(is)
        };
        Menu::new("desk:profile", at, all.into_iter().map(row).collect())
    }
}

impl Dialog for YourDesk {
    fn title(&self, _: &App) -> String {
        TITLE.into()
    }

    fn describes(&self, app: &App) -> Option<String> {
        let name = ai_name(app);
        let live = "swarms on your computer, live. Every yes asks you to unlock this phone first.";
        self.live.connected.then(|| format!("{name}'s {live}"))
    }

    fn width(&self) -> f32 {
        560.0
    }

    fn body(&self, kit: &Kit, app: &App, _room: i32) -> Option<Node> {
        let pen = Pen { kit, busy: self.busy(), writing: self.writing.as_ref() };
        let mut form = Vec::new();
        form.extend(self.live.note.as_ref().map(|note| pen.medium(note)));
        form.extend(self.letters.problem.as_ref().map(|why| pen.medium(why)));
        form.extend(self.unsent.then(|| pen.medium(UNSENT)));
        if self.letters.feed.is_some() {
            // A feed stays from when sync was on: nothing is promised through a sync that is off.
            let through = if crate::sync::on(app) {
                "Not reachable now: through sync instead. What you send is signed and taken at your desk's next sync; this is \
                 the desk as it last wrote."
            } else {
                "Not reachable now: this is the desk as it last wrote. Sync is off on this phone, so nothing can be sent."
            };
            let mut lines = vec![pen.quiet(through)];
            let said = &self.letters.said;
            for (seq, words) in &said[said.len().saturating_sub(3)..] {
                lines.push(pen.clipped(&format!("Letter {seq}: {words}"), 2, Role::Text, false));
            }
            form.push(Node::column(0, Bias::START, lines));
        }
        let feed = self.shown();
        if self.live.connected && feed.is_none() {
            form.push(kit.working("Waiting for the desk", None));
        }
        if let Some(feed) = feed {
            form.extend(questions(&pen, feed));
            form.extend(self.asks_part(&pen, app.assistant(), feed));
            form.extend(reviews(&pen, feed));
            let mut crews: Vec<Node> = feed.crews.iter().map(|c| crew(&pen, c)).collect();
            if crews.is_empty() {
                crews.push(pen.quiet("None running."));
            }
            form.push(pen.labelled("Swarms", crews));
            form.extend(self.start_part(&pen, feed));
            form.extend(schedules_part(&pen, feed));
            form.extend(feed.swarm.as_ref().and_then(|swarm| self.swarm.section(&pen, swarm)));
        }
        let gap = kit.px(tokens().grid.line as f32);
        Some(Node::column(gap, Bias::START, form).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let mut row = vec![kit.action("Close", ActionStyle::default()).pressing(Press::new(CLOSE))];
        if !self.live.connected {
            let primary = ActionStyle { primary: true, ..ActionStyle::default() };
            row.push(kit.action("Try again", primary).pressing(Press::new(AGAIN)));
        }
        row
    }

    fn chose_at(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> After {
        self.writing = None;
        if name == PROFILE {
            app.menu = Some(self.profiles(drawn.under_choice(PROFILE)));
        } else if let Some(menu) = self
            .shown()
            .and_then(|f| f.swarm.as_ref())
            .and_then(|f| self.swarm.menu(f, name, &|name| drawn.under_choice(name)))
        {
            app.menu = Some(menu);
        } else {
            return self.chose(app, name);
        }
        After::Stays
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        // Asked before anything is signed, and before the words that would go with it are taken.
        let unreached = !self.live.connected && !crate::sync::on(app);
        self.unsent = false;
        match name {
            CLOSE => return After::Closes,
            AGAIN => self.call(),
            BRIEF => self.writing = Some(Writing::new(BRIEF, &self.brief, false)),
            MINUTES => self.writing = Some(Writing::new(MINUTES, &self.minutes(), false)),
            WHY => self.writing = Some(Writing::new(WHY, &self.why, false)),
            NEXT => self.next_asked(),
            SINGLY => {
                self.singly = true;
                self.asked = RefCell::default();
            }
            _ if name.starts_with(OPENS) => {
                let id = name[OPENS.len()..].to_string();
                match self.opened.iter().position(|had| *had == id) {
                    Some(at) => drop(self.opened.remove(at)),
                    None => self.opened.push(id),
                }
            }
            INSIDE => self.inside_only = !self.inside_only,
            START if unreached => self.unsent = self.start_minutes().is_ok(),
            START => self.start(),
            _ => {
                let feed = self.live.feed.as_ref().or(self.letters.feed.as_ref()).and_then(|f| f.swarm.as_ref());
                if unreached && (Swarm::sends(name) || self.asks(name).is_some()) {
                    self.unsent = true;
                } else if let Some(feed) = feed.filter(|_| Swarm::has(name)) {
                    self.writing = self.swarm.writes(name);
                    let busy = self.busy();
                    let feed = feed.clone();
                    if let Some(asks) = self.swarm.chose(&feed, name, busy) {
                        self.send(asks);
                    }
                } else if let Some(asks) = self.asks(name) {
                    if let RemoteMessage::Decide(m) = &asks.0
                        && !self.busy()
                    {
                        // Its words go with it, and are none of the next one's.
                        (self.told, self.why) = (Some(m.yes), String::new());
                        self.sent.push(m.print.clone());
                    }
                    self.send(asks);
                }
            }
        }
        After::Stays
    }

    fn typed(&mut self, _: &mut App, words: &str) -> bool {
        self.wrote(&Input::Typed(words))
    }

    fn key(&mut self, _: &mut App, key: &str) -> bool {
        self.wrote(&Input::Key(key, false, false, false))
    }

    fn said(&mut self, _: &mut App, words: &str) -> bool {
        self.wrote(&Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }

    /// What the phone's threads said since: taken in here alone, and drawn at once, so what is pressed is what was drawn.
    fn lives(&mut self, app: &mut App, _rested: bool, _time: i64) -> bool {
        let mut changed = heard(&mut self.calling, |_| {});
        let mut letter = false;
        changed |= heard(&mut self.sending, |written| letter |= written.unwrap_or_default());
        if letter {
            super::written(app);
        }
        let syncs = super::held(app).map_or(0, |remote| remote.syncs);
        let live = self.phone.0.live();
        let moved = (live.connected, live.busy) != (self.live.connected, self.live.busy);
        if live != self.live {
            (self.live, changed) = (live, true);
            self.unsent &= !self.live.connected;
        }
        if moved || syncs != self.syncs {
            self.syncs = syncs;
            self.read();
        }
        let letters = &mut self.letters;
        changed
            | heard(&mut self.reading, |read| {
                *letters = read.unwrap_or_else(|why| Letters { problem: Some(why), ..Letters::default() });
            })
    }
}
