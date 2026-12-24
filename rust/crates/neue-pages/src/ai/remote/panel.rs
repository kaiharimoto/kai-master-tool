//! Your desk, on the phone (`RemotePanel.kt`): the questions waiting, the crews' changes, the crews and each task's Stop, a
//! Start under a profile the desk keeps, the schedules, and Heavy Swarm. What is signed is what is shown: each print is worked
//! out here from the words on screen, and one too long to show whole is never signed from here.

use neue_core::ai::crew::crew_fold::TaskState;
use neue_core::ai::crew::{crew_form, schedules};
use neue_core::ai::feedback::{GOOD, NOT_GOOD};
use neue_core::ai::remote::remote_feed::{Crew, Profile, Question, RemoteFeed, Sched, Task};
use neue_core::ai::remote::remote_messages::{
    self as messages, ASSUME, Answer, Feedback, NO, RemoteMessage, Review, Schedule, Start, Stop, YES,
};
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::{Remote, send, swarm};
use crate::ai::context::{form, labelled};
use crate::ai::course::monitor::first;
use crate::desk::Input;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{After, App, Dialog, Drawn, Field, Menu, Row};

const CLOSE: &str = "ai:remote:close";
const AGAIN: &str = "ai:remote:again";
const PROFILE: &str = "ai:remote:profile";
const BRIEF: &str = "ai:remote:brief";
const MINUTES: &str = "ai:remote:minutes";
const INSIDE: &str = "ai:remote:inside";
const START: &str = "ai:remote:start";
/// What each thing done with an item begins with, then its place: a question, a change, a crew, a schedule.
const ANSWERS: [(&str, &str, &str); 3] =
    [("No", "ai:remote:no:", NO), ("Assume", "ai:remote:assume:", ASSUME), ("Yes", "ai:remote:yes:", YES)];
const REVIEWS: [(&str, &str); 4] = [
    ("Undo", "ai:remote:undo:"),
    ("Good", "ai:remote:good:"),
    ("Not good", "ai:remote:bad:"),
    ("Keep", "ai:remote:keep:"),
];
const STOP: &str = "ai:remote:stop:";
const TURN: &str = "ai:remote:turn:";
const CONFIRM: &str = "ai:remote:confirm:";

/// Said on an item too long to show whole on the phone: it is never signed from here.
const TOO_LONG: &str = "Too long for the phone: open it on the desk.";

/// Actions side by side under what they are of, breaking where there is no room.
pub(super) fn ways(kit: &Kit, ways: Vec<Node>) -> Node {
    Node::flow(0, Along::Start, 0, ways).outside(vec![kit.flush_start()])
}

/// An action, which waits while a message is on its way.
pub(super) fn act(kit: &Kit, says: &str, name: String, style: ActionStyle, busy: bool) -> Node {
    kit.action(says, ActionStyle { disabled: busy, ..style }).pressing(Press::new(name).unless(busy, None))
}

/// Words no longer than `most` lines.
pub(super) fn lines(kit: &Kit, said: &str, most: usize, quiet: bool) -> Node {
    let ink = if quiet { kit.colors.quiet } else { kit.colors.ink };
    kit.nu_text(said, Role::Text, ink, Some(most), TextAlign::Left)
}

fn item(kit: &Kit, parts: Vec<Node>) -> Node {
    let pad = kit.px(tokens().grid.unit as f32);
    Node::column(0, Bias::START, parts).with(Modifier::Padding(0, pad, 0, pad))
}

struct Desk {
    /// The minutes as they are typed, and the profile they were read from.
    minutes: Option<(Profile, String)>,
    brief: String,
    /// Nothing from outside the app.
    inside: bool,
    writing: Option<Writing>,
    swarm: swarm::Tabs,
}

/// The dialog opened.
pub fn open(app: &mut App) {
    app.with(|remote: &mut Remote, _| (remote.profile, remote.campaign) = (None, None));
    app.open_dialog(Desk {
        minutes: None,
        brief: String::new(),
        inside: false,
        writing: None,
        swarm: swarm::Tabs::default(),
    });
}

fn state(task: &Task) -> Option<TaskState> {
    use TaskState::{Cancelled, Done, Failed, Queued, Running, Stopped};
    let named = |state: &TaskState| {
        let name = match state {
            Queued => "queued",
            Running => "running",
            Done => "done",
            Failed => "failed",
            Cancelled => "cancelled",
            Stopped => "stopped",
        };
        name == task.state
    };
    [Queued, Running, Done, Failed, Cancelled, Stopped].into_iter().find(named)
}

/// The place after `lead` in `name`.
pub(super) fn at(name: &str, lead: &str) -> Option<usize> {
    name.strip_prefix(lead)?.parse().ok()
}

fn questions(kit: &Kit, feed: &RemoteFeed, busy: bool) -> Option<Node> {
    let one = |(i, q): (usize, &Question)| {
        let mut parts = vec![kit.words(&q.title, true, false)];
        if q.too_long {
            parts.push(kit.words(TOO_LONG, false, true));
        } else {
            if !kotlin::is_blank(&q.detail) {
                parts.push(kit.words(&q.detail, false, false));
            }
            let answers = ANSWERS.map(|(says, of, reply)| {
                let style = ActionStyle { primary: reply == YES, ..ActionStyle::default() };
                act(kit, says, format!("{of}{i}"), style, busy)
            });
            parts.push(ways(kit, answers.into()));
        }
        item(kit, parts)
    };
    let all: Vec<Node> = feed.questions.iter().enumerate().map(one).collect();
    (!all.is_empty()).then(|| labelled(kit, "Waiting for you", all))
}

fn reviews(kit: &Kit, feed: &RemoteFeed, busy: bool) -> Option<Node> {
    if feed.reviews.is_empty() {
        return None;
    }
    let about = "Each one signed after you unlock: nothing is kept by itself.";
    let mut all = vec![kit.words(about, false, true)];
    all.extend(feed.reviews.iter().enumerate().map(|(i, r)| {
        let mut parts = vec![kit.words(&format!("{} \u{2014} {}", r.on, r.summary), true, false)];
        if r.too_long {
            parts.push(kit.words(TOO_LONG, false, true));
        } else {
            let outside = if r.outside { " \u{b7} it read outside the app" } else { "" };
            parts.push(kit.words(&format!("{}{outside}", r.who), false, true));
            if !kotlin::is_blank(&r.words) {
                parts.push(kit.words(&r.words, false, false));
            }
            let does = REVIEWS.map(|(says, of)| {
                let style = ActionStyle { primary: says == "Keep", ..ActionStyle::default() };
                act(kit, says, format!("{of}{i}"), style, busy)
            });
            parts.push(ways(kit, does.into()));
        }
        item(kit, parts)
    }));
    Some(labelled(kit, "Changes waiting for your Keep", all))
}

fn crews(kit: &Kit, feed: &RemoteFeed, busy: bool) -> Node {
    let plain = ActionStyle::default();
    let one = |(i, crew): (usize, &Crew)| {
        let over = if crew.over { " \u{b7} over" } else { "" };
        let mut parts = vec![kit.words(&format!("{}{over}", crew.title), true, false)];
        if !kotlin::is_blank(&crew.limit) {
            parts.push(kit.words(&crew.limit, false, true));
        }
        for (t, task) in crew.tasks.iter().enumerate() {
            let state = state(task);
            let word: &str = state.map_or(&task.state, |state| state.word());
            let blank = kotlin::is_blank(&task.progress);
            let progress = if blank { String::new() } else { format!(" \u{b7} {}", task.progress) };
            parts.push(lines(kit, &format!("{} \u{b7} {word}{progress}", task.role), 2, false));
            if !kotlin::is_blank(&task.report) {
                parts.push(lines(kit, &task.report, 6, true));
            }
            if !crew.over && matches!(state, Some(TaskState::Running | TaskState::Queued)) {
                let stop = act(kit, &format!("Stop this {}", task.role), format!("{STOP}{i}:{t}"), plain, busy);
                parts.push(stop.outside(vec![kit.flush_start()]));
            }
        }
        if !crew.over {
            let stop = act(kit, "Stop the swarm", format!("{STOP}{i}"), plain, busy);
            parts.push(stop.outside(vec![kit.flush_start()]));
        }
        item(kit, parts)
    };
    let mut all: Vec<Node> = feed.crews.iter().enumerate().map(one).collect();
    if all.is_empty() {
        all.push(kit.words("None running.", false, true));
    }
    labelled(kit, "Swarms", all)
}

/// What a schedule may be turned to: on, or put off.
fn turns(s: &Sched) -> (&'static str, &'static str) {
    if s.paused { ("Resume", "resume") } else { ("Pause", "pause") }
}

fn scheduled(kit: &Kit, feed: &RemoteFeed, busy: bool) -> Option<Node> {
    let plain = ActionStyle::default();
    let one = |(i, s): (usize, &Sched)| {
        let refused = |why: &str| vec![kit.words(&s.brief, true, false), kit.words(why, false, true)];
        let parts = match &s.schedule {
            _ if s.too_long => refused(TOO_LONG),
            None => refused("Update Neue on your computer to act on this schedule from here."),
            Some(whole) => {
                let paused = if s.paused { " \u{b7} paused" } else { "" };
                let here = if s.runs_here { "" } else { " \u{b7} not confirmed on the desk" };
                let mut does = vec![act(kit, turns(s).0, format!("{TURN}{i}"), plain, busy)];
                if !s.runs_here {
                    let primary = ActionStyle { primary: true, ..plain };
                    does.push(act(kit, "Confirm", format!("{CONFIRM}{i}"), primary, busy));
                }
                vec![
                    kit.words(&whole.brief, true, false),
                    kit.words(&schedules::card(whole), false, false),
                    kit.words(&format!("{}{paused}{here}", s.rhythm), false, true),
                    ways(kit, does),
                ]
            }
        };
        item(kit, parts)
    };
    let all: Vec<Node> = feed.schedules.iter().enumerate().map(one).collect();
    (!all.is_empty()).then(|| labelled(kit, "Schedules", all))
}

/// The profile `chosen` by its name; the first where it is none of the desk's.
fn profile<'a>(feed: &'a RemoteFeed, chosen: Option<&String>) -> Option<&'a Profile> {
    feed.profiles.iter().find(|p| chosen == Some(&p.name)).or_else(|| feed.profiles.first())
}

impl Desk {
    /// The minutes said: what is typed, but for another profile's.
    fn minutes(&self, of: &Profile) -> String {
        let typed = self.minutes.as_ref().filter(|(from, _)| from == of);
        typed.map_or_else(|| of.minutes.to_string(), |(_, said)| said.clone())
    }

    /// Why a crew cannot be started.
    fn why(&self, of: &Profile) -> Option<String> {
        if kotlin::is_blank(&self.brief) {
            return Some("Say what to do.".to_string());
        }
        let good = self.minutes(of).parse().is_ok_and(|m: i32| (1..=crew_form::MAX_MINUTES).contains(&m));
        (!good).then(|| format!("Between 1 and {} minutes.", crew_form::MAX_MINUTES))
    }

    fn starts(&self, kit: &Kit, feed: &RemoteFeed, of: Option<&Profile>, busy: bool) -> Option<Node> {
        let of = of?;
        let why = self.why(of);
        let deck = if kotlin::is_blank(&feed.deck_name) {
            "No deck is open on your desk.".to_string()
        } else {
            format!("On {}, the deck open on your desk.", feed.deck_name)
        };
        let writing = self.writing.as_ref();
        let (said, caret) = parts::written(writing, BRIEF, &self.brief);
        let brief = kit.field_typed(said, Some("What to do"), "", caret, None);
        let kept = self.minutes(of);
        let (said, caret) = parts::written(writing, MINUTES, &kept);
        let minutes = kit.field_typed(said, Some("Minutes"), "", caret, None);
        let minutes = minutes.outside(vec![Modifier::Width(kit.px(96.0)), Modifier::Press(Press::field(MINUTES))]);
        let off = busy || why.is_some();
        let style = ActionStyle { primary: true, disabled: off, ..ActionStyle::default() };
        let start = kit.action("Start the swarm", style).pressing(Press::new(START).unless(off, why.as_deref()));
        let inside = "Nothing from outside the app";
        let press = Press::new(INSIDE).caption(if self.inside { "Turn off" } else { "Turn on" });
        let mut holds = vec![
            kit.words("Under a profile saved on your desk; what it may do is set there.", false, true),
            kit.words(&deck, false, false),
            kit.choice_menu(&of.name).pressing(Press::labelled(PROFILE, "Profile")),
            brief.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(BRIEF))]),
            kit.toggle(self.inside, inside, true).pressing(press).outside(vec![kit.flush_start()]),
            Node::row(kit.px((tokens().grid.unit * 2) as f32), Bias::END, vec![minutes, start]),
        ];
        holds.extend(why.map(|why| kit.words(&why, false, true)));
        Some(labelled(kit, "Start a swarm", holds))
    }

    /// A press on something of the desk's own, and the message it is.
    fn message(&mut self, feed: &RemoteFeed, of: Option<&Profile>, name: &str) -> Option<(RemoteMessage, String)> {
        for (_, of, reply) in ANSWERS {
            let Some(q) = at(name, of).and_then(|i| feed.questions.get(i)).filter(|q| !q.too_long) else { continue };
            let (print, asked) =
                if reply == YES { (messages::print_question(q), q.title.clone()) } else { Default::default() };
            let answer = Answer {
                conversation: q.conversation.clone(),
                question: q.id.clone(),
                reply: reply.to_string(),
                approval: None,
                print,
            };
            return Some((RemoteMessage::Answer(answer), asked));
        }
        for (says, of) in REVIEWS {
            let Some(r) = at(name, of).and_then(|i| feed.reviews.get(i)).filter(|r| !r.too_long) else { continue };
            let (conversation, change, print) = (r.conversation.clone(), r.n.clone(), messages::print_change(r));
            let message = match says {
                "Undo" | "Keep" => {
                    RemoteMessage::Review(Review { conversation, change, keep: says == "Keep", approval: None, print })
                }
                _ => {
                    let kind = if says == "Good" { GOOD } else { NOT_GOOD }.to_string();
                    RemoteMessage::Feedback(Feedback { conversation, change, kind, approval: None, print })
                }
            };
            return Some((message, format!("{}, {}", r.on, r.summary)));
        }
        if let Some(which) = name.strip_prefix(STOP) {
            let (crew, task) = which.split_once(':').map_or((which, None), |(crew, task)| (crew, Some(task)));
            let crew = feed.crews.get(crew.parse::<usize>().ok()?)?;
            let task = match task {
                Some(task) => crew.tasks.get(task.parse::<usize>().ok()?)?.id.clone(),
                None => String::new(),
            };
            let stop = Stop { conversation: crew.conversation.clone(), task };
            return Some((RemoteMessage::Stop(stop), String::new()));
        }
        if name == START {
            let of = of?;
            if self.why(of).is_some() {
                return None;
            }
            let start = Start {
                profile: of.name.clone(),
                brief: kotlin::trim(&self.brief).to_string(),
                minutes: self.minutes(of).parse().ok()?,
                approval: None,
                deck: feed.deck.clone(),
                deck_name: feed.deck_name.clone(),
                inside_only: self.inside,
            };
            self.brief = String::new();
            return Some((RemoteMessage::Start(start), String::new()));
        }
        let (s, confirms) = match at(name, TURN) {
            Some(i) => (feed.schedules.get(i)?, false),
            None => (feed.schedules.get(at(name, CONFIRM)?)?, true),
        };
        let whole = s.schedule.as_ref().filter(|_| !s.too_long)?;
        let (op, asked) = if confirms { ("confirm", schedules::card(whole)) } else { (turns(s).1, String::new()) };
        let schedule =
            Schedule { id: s.id.clone(), op: op.to_string(), print: schedules::print(whole), approval: None };
        Some((RemoteMessage::Schedule(schedule), asked))
    }

    fn takes(&mut self, app: &App, input: &Input<'_>) -> bool {
        let Some(writing) = &mut self.writing else { return false };
        match writing.takes(input) {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => self.writing = None,
            Wrote::Changed => {
                let text = writing.field.text().to_string();
                match writing.name.as_str() {
                    BRIEF => {
                        self.brief = first(&text, messages::MOST / 2);
                        writing.kept(self.brief.clone());
                    }
                    MINUTES => {
                        let said: String = text.chars().filter(char::is_ascii_digit).take(4).collect();
                        writing.kept(said.clone());
                        let remote = app.held::<Remote>();
                        let of = remote.and_then(|remote| profile(remote.shown()?, remote.profile.as_ref()));
                        self.minutes = of.map(|of| (of.clone(), said));
                    }
                    name => self.swarm.says(name, text.clone()),
                }
            }
        }
        true
    }
}

impl Dialog for Desk {
    fn title(&self, _: &App) -> String {
        "Your desk".to_string()
    }

    fn describes(&self, app: &App) -> Option<String> {
        let name = &app.settings().ai.name;
        app.held::<Remote>()
            .is_some_and(|remote| remote.connected)
            .then(|| format!("{name}'s swarms on your computer, live. Every yes asks you to unlock this phone first."))
    }

    fn width(&self) -> f32 {
        560.0
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let remote = app.held::<Remote>()?;
        let mut parts: Vec<Node> = Vec::new();
        parts.extend(remote.note.as_ref().map(|note| kit.words(note, true, false)));
        parts.extend(remote.problem.as_ref().filter(|_| !remote.connected).map(|why| kit.words(why, true, false)));
        if remote.by_sync().is_some() {
            let about = "Not reachable now: through sync instead. What you send is signed and taken at your desk's next sync; \
                         this is the desk as it last wrote.";
            let mut said = vec![kit.words(about, false, true)];
            let letters = &remote.replies[remote.replies.len().saturating_sub(3)..];
            said.extend(letters.iter().map(|r| lines(kit, &format!("Letter {}: {}", r.seq, r.said), 2, false)));
            parts.push(Node::column(0, Bias::START, said));
        }
        let feed = remote.shown();
        if remote.connected && feed.is_none() {
            parts.push(kit.working("Waiting for the desk", None));
        }
        if let Some(feed) = feed {
            let busy = remote.busy;
            parts.extend(questions(kit, feed, busy));
            parts.extend(reviews(kit, feed, busy));
            parts.push(crews(kit, feed, busy));
            parts.extend(self.starts(kit, feed, profile(feed, remote.profile.as_ref()), busy));
            parts.extend(scheduled(kit, feed, busy));
            let swarm = feed.swarm.as_ref();
            let on = remote.campaign.as_deref();
            parts.extend(swarm.and_then(|swarm| self.swarm.draw(kit, (swarm, on), busy, self.writing.as_ref())));
        }
        Some(form(kit, parts))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let mut out = vec![kit.action("Close", ActionStyle::default()).pressing(Press::new(CLOSE))];
        if !app.held::<Remote>().is_some_and(|remote| remote.connected) {
            let primary = ActionStyle { primary: true, ..ActionStyle::default() };
            out.push(kit.action("Try again", primary).pressing(Press::new(AGAIN)));
        }
        out
    }

    fn chose_at(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> After {
        self.writing = None;
        let of = app.held::<Remote>().map(|r| (r.shown().cloned(), r.profile.clone(), r.campaign.clone()));
        let Some((Some(feed), chosen, campaign)) = of else { return self.chose(app, name) };
        let of = profile(&feed, chosen.as_ref());
        match name {
            CLOSE | AGAIN => return self.chose(app, name),
            PROFILE => {
                let now = of.map(|p| &p.name);
                let rows = feed.profiles.iter().map(|p| {
                    let to = p.name.clone();
                    let choose =
                        move |app: &mut App| app.with(|remote: &mut Remote, _| remote.profile = Some(to.clone()));
                    Row::new(p.name.as_str(), p.name.as_str(), choose).chosen(now == Some(&p.name))
                });
                app.menu = Some(Menu::new("ai-remote-profile", drawn.under_choice(PROFILE), rows.collect()));
            }
            swarm::CAMPAIGN => {
                let campaigns = feed.swarm.iter().flat_map(|swarm| &swarm.campaigns);
                let now = campaign.or_else(|| campaigns.clone().next().map(|c| c.id.clone()));
                let rows = campaigns.map(|c| {
                    let to = c.id.clone();
                    let choose =
                        move |app: &mut App| app.with(|remote: &mut Remote, _| remote.campaign = Some(to.clone()));
                    Row::new(c.id.as_str(), c.name.as_str(), choose).chosen(now.as_ref() == Some(&c.id))
                });
                app.menu = Some(Menu::new("ai-remote-campaign", drawn.under_choice(name), rows.collect()));
            }
            BRIEF => self.writing = Some(Writing::new(BRIEF, &self.brief, false)),
            MINUTES => {
                let said = of.map(|of| self.minutes(of));
                self.writing = said.map(|said| Writing::new(MINUTES, &said, false));
            }
            INSIDE => self.inside = !self.inside,
            _ => {
                let done = feed.swarm.as_ref().and_then(|swarm| self.swarm.chose((swarm, campaign.as_deref()), name));
                let message = match done {
                    Some(swarm::Did::Writes(writing)) => {
                        self.writing = Some(writing);
                        None
                    }
                    Some(swarm::Did::Sends(message, asked)) => Some((*message, asked)),
                    Some(swarm::Did::Changed) => None,
                    None => self.message(&feed, of, name),
                };
                if let Some((message, asked)) = message {
                    send(app, message, &asked);
                }
            }
        }
        After::Stays
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            CLOSE => return After::Closes,
            AGAIN => app.missing("Reaching your desk from a phone"),
            _ => {}
        }
        After::Stays
    }

    fn typed(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Typed(words))
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        self.takes(app, &Input::Key(key, false, false, false))
    }

    fn said(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|writing| writing.field.text())
    }
}
