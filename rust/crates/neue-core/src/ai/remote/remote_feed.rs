//! `core/ai/remote/RemoteFeed.kt`: what the desk shows a paired phone: its crews, the questions waiting, the schedules, the
//! profiles a Start may name and the changes waiting for a Keep. Words and states only. What a print covers is never cut:
//! an item too long to show whole goes as a name, with nothing to sign.
//!
//! Parity lane: `remote-feed`.

use crate::ai::crew::schedules::{self, Schedule};
use crate::ai::questions::asking::MOST_OPEN;
use crate::ai::questions::{telling, tray};
use crate::ai::swarm::swarm_feed::SwarmFeed;
use crate::ai::take;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

kotlinx_class! {
    /// `RemoteFeed.Profile`: a profile a Start may name.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Profile {
        /// Its name.
        "name" => pub name: String,
        /// The minutes last given it at the desk.
        "minutes" => pub minutes: i32,
    }
}

kotlinx_class! {
    /// `RemoteFeed.Task`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Task {
        /// Its id.
        "id" => pub id: String,
        /// Its role.
        "role" => pub role: String,
        /// Its state.
        "state" => pub state: String,
        /// Its last line.
        "progress" => pub progress: String = String::new(),
        /// Its report.
        "report" => pub report: String = String::new(),
    }
}

kotlinx_class! {
    /// `RemoteFeed.Crew`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Crew {
        /// Its conversation.
        "conversation" => pub conversation: String,
        /// Its title.
        "title" => pub title: String,
        /// Its tasks.
        "tasks" => pub tasks: Vec<Task>,
        /// Whether its run is over.
        "over" => pub over: bool = false,
        /// What stopped it.
        "limit" => pub limit: String = String::new(),
    }
}

kotlinx_class! {
    /// `RemoteFeed.Question`: one waiting in the tray.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Question {
        /// Its conversation.
        "conversation" => pub conversation: String,
        /// Its id.
        "id" => pub id: String,
        /// Who asks.
        "who" => pub who: String,
        /// What.
        "title" => pub title: String,
        /// The rest of it.
        "detail" => pub detail: String,
        /// What a yes signs with its id.
        "print" => pub print: String = String::new(),
        /// Too long to show whole.
        "tooLong" => pub too_long: bool = false,
        /// How long all of its detail is, where what is sent of it is cut: then it is answered with a yes at the desk alone.
        "cut" => pub cut: i32 = 0,
    }
}

kotlinx_class! {
    /// `RemoteFeed.Change`: one waiting for a Keep.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Change {
        /// Its conversation.
        "conversation" => pub conversation: String,
        /// Its number.
        "n" => pub n: String,
        /// Who made it.
        "who" => pub who: String,
        /// On what.
        "on" => pub on: String,
        /// Its words.
        "words" => pub words: String,
        /// What it changed.
        "summary" => pub summary: String,
        /// Whether it read outside the app.
        "outside" => pub outside: bool = false,
        /// What the phone signs with its number.
        "print" => pub print: String = String::new(),
        /// Too long to show whole.
        "tooLong" => pub too_long: bool = false,
    }
}

kotlinx_class! {
    /// `RemoteFeed.Sched`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Sched {
        /// Its id.
        "id" => pub id: String,
        /// Its brief.
        "brief" => pub brief: String,
        /// How often, in words.
        "rhythm" => pub rhythm: String,
        /// Whether it is paused.
        "paused" => pub paused: bool,
        /// Whether it runs on this desk.
        "runsHere" => pub runs_here: bool,
        /// Its print.
        "print" => pub print: String = String::new(),
        /// The schedule whole, which the phone works the print out from.
        "schedule" => pub schedule: Option<Schedule> = None,
        /// Too long to show whole.
        "tooLong" => pub too_long: bool = false,
    }
}

kotlinx_class! {
    /// A question of the tray (IMPROVEMENTS 126), as the phone is shown it: Rust's own. The run does not wait for it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Ask {
        /// Its deck.
        "deck" => pub deck: String,
        /// What that is called.
        "deckName" => pub deck_name: String,
        /// The question whole, which the phone works the print out from; none for one too long to show whole.
        "question" => pub question: Option<tray::Question> = None,
        /// The change as the desk reads it out of the question's data; empty where it makes none.
        "change" => pub change: String = String::new(),
        /// The earlier ones it is like, each in a line with what the person said.
        "earlier" => pub earlier: Vec<String> = Vec::new(),
        /// What it is called: the line that stands for it where several are asked at once, or what it asks, cut, where it is too long.
        "title" => pub title: String = String::new(),
        /// Too long to show whole.
        "tooLong" => pub too_long: bool = false,
        /// Several that are asked at once, each whole and called by its title: what one swarm wrote of one deck after reading outside the app. This
        /// is none by itself then, and says in `title` and `change` what all of them are.
        "parts" => pub parts: Vec<Ask> = Vec::new(),
        /// How much of what the same swarm wrote of the deck the app proved, so that it is in already. It is told and decides nothing.
        "proved" => pub proved: i32 = 0,
        /// How much of what is asked was proved too and waits, for a run puts in so much at most.
        "over" => pub over: i32 = 0,
        /// Not all of what is asked was put in: some of it changed something or took it out.
        "mixed" => pub mixed: bool = false,
    }
}

kotlinx_class! {
    /// `RemoteFeed`.
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct RemoteFeed {
        /// The crews.
        "crews" => pub crews: Vec<Crew> = Vec::new(),
        /// The questions waiting.
        "questions" => pub questions: Vec<Question> = Vec::new(),
        /// The schedules.
        "schedules" => pub schedules: Vec<Sched> = Vec::new(),
        /// The profiles a Start may name.
        "profiles" => pub profiles: Vec<Profile> = Vec::new(),
        /// The changes waiting for a Keep.
        "reviews" => pub reviews: Vec<Change> = Vec::new(),
        /// The desk's address through the door; empty for the home network alone.
        "door" => pub door: String = String::new(),
        /// The deck open on the desk.
        "deck" => pub deck: String = String::new(),
        /// Its name.
        "deckName" => pub deck_name: String = String::new(),
        /// Heavy Swarm, bounded on its own; none while it is off.
        "swarm" => pub swarm: Option<SwarmFeed> = None,
        /// The tray's questions.
        "asks" => pub asks: Vec<Ask> = Vec::new(),
        /// How many more wait at the desk than come with this.
        "asksMore" => pub asks_more: i32 = 0,
    }
}

/// `RemoteFeed.MOST`.
pub const MOST: usize = 30;
/// `RemoteFeed.ITEM_MOST`: the most characters of one item the phone is sent to sign.
pub const ITEM_MOST: usize = 2_000;
/// `RemoteFeed.BYTES_MOST`.
pub const BYTES_MOST: usize = 256_000;

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

fn whole(parts: &[&str]) -> bool {
    parts.iter().map(|p| kotlin::length(p)).sum::<usize>() <= ITEM_MOST
}

fn question(q: &Question) -> Question {
    if whole(&[&q.who, &q.title, &q.detail]) {
        return q.clone();
    }
    Question {
        who: take(&q.who, 40),
        title: take(&q.title, 160),
        detail: String::new(),
        print: String::new(),
        too_long: true,
        ..q.clone()
    }
}

/// Several asked at once are sent without what is too long for a phone, whose yes is to what it shows; that is counted beside them.
fn asked(a: &Ask) -> Vec<Ask> {
    if a.parts.is_empty() {
        return vec![ask(a)];
    }
    let (long, mut parts): (Vec<Ask>, Vec<Ask>) = a.parts.iter().map(ask).partition(|a| a.too_long);
    // No letter is for more than so many: the others are asked once these are answered, and their number is said.
    let rest = parts.split_off(parts.len().min(MOST_OPEN)).len();
    let more = if rest == 0 { String::new() } else { format!(". {rest} more come after these") };
    let left = match &long[..] {
        [] => None,
        [one] => Some(one.clone()),
        [one, ..] => Some(Ask { title: format!("{} things a swarm wrote", long.len()), ..one.clone() }),
    };
    let short = match parts.len() {
        0 => None,
        1 => parts.into_iter().next(),
        _ => Some(Ask { title: format!("{}{more}", telling::several(parts.len())), parts, ..a.clone() }),
    };
    short.into_iter().chain(left).collect()
}

fn ask(a: &Ask) -> Ask {
    let Some(q) = &a.question else { return a.clone() };
    let points = q.pro.iter().chain(&q.con).flat_map(|p| [p.text.as_str(), &p.from]);
    let its = [a.deck_name.as_str(), &a.title, &a.change, &q.claim, &q.why, &q.changes, &q.unlike].into_iter();
    // The change as data is signed with the rest and has to come with it, so it counts as the words do.
    let data = q.does.iter().flat_map(|d| [d.data.as_str(), &d.was, &d.key, &d.of]);
    let events = q.events.iter().map(|e| e.words.as_str());
    let more = q.outside.iter().chain(&a.earlier).map(String::as_str).chain(data).chain(events);
    if whole(&its.chain(points).chain(more).collect::<Vec<_>>()) {
        return a.clone();
    }
    Ask {
        deck: a.deck.clone(),
        deck_name: take(&a.deck_name, 80),
        question: None,
        change: String::new(),
        earlier: Vec::new(),
        title: take(&q.claim, 160),
        too_long: true,
        parts: Vec::new(),
        proved: a.proved,
        over: a.over,
        mixed: a.mixed,
    }
}

fn schedule(s: &Sched) -> Sched {
    if s.schedule.as_ref().is_none_or(|s| whole(&[&schedules::card(s)])) {
        return s.clone();
    }
    Sched { brief: take(&s.brief, 120), print: String::new(), schedule: None, too_long: true, ..s.clone() }
}

fn change(r: &Change) -> Change {
    if whole(&[&r.who, &r.on, &r.words, &r.summary]) {
        return r.clone();
    }
    Change {
        who: take(&r.who, 40),
        on: take(&r.on, 120),
        words: String::new(),
        summary: take(&r.summary, 120),
        print: String::new(),
        too_long: true,
        ..r.clone()
    }
}

fn crew(c: &Crew) -> Crew {
    let task = |t: &Task| Task { progress: take(&t.progress, 200), report: take(&t.report, 600), ..t.clone() };
    Crew { title: take(&c.title, 120), tasks: c.tasks.iter().take(MOST).map(task).collect(), ..c.clone() }
}

impl RemoteFeed {
    /// `clipped(most)`: a glance of each, at most so many.
    #[must_use]
    pub fn clipped(&self, most: usize) -> Self {
        let asks: Vec<Ask> = self.asks.iter().flat_map(asked).collect();
        let more = i32::try_from(asks.len().saturating_sub(most)).unwrap_or(i32::MAX);
        Self {
            asks_more: self.asks_more.saturating_add(more),
            crews: self.crews.iter().take(most).map(crew).collect(),
            questions: self.questions.iter().take(most).map(question).collect(),
            schedules: self.schedules.iter().take(most).map(schedule).collect(),
            reviews: self.reviews.iter().take(most).map(change).collect(),
            asks: asks.into_iter().take(most).collect(),
            ..self.clone()
        }
    }
}

/// `RemoteFeed.encode(f)`: clipped, and fewer of each until the whole fits [`BYTES_MOST`].
///
/// # Errors
///
/// Never, for what this class holds.
pub fn encode(f: &RemoteFeed) -> Result<String, Failure> {
    let mut most = MOST;
    loop {
        let text = kotlinx::encode(&f.clipped(most), &JSON)?;
        if most == 0 || kotlin::length(&text) <= BYTES_MOST {
            return Ok(text);
        }
        most /= 2;
    }
}

/// `RemoteFeed.decode(text)`.
#[must_use]
pub fn decode(text: &str) -> Option<RemoteFeed> {
    kotlinx::decode(text, &JSON).ok()
}
