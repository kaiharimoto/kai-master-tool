//! `RemoteDesk.kt`: what a paired phone sees of the desk, and what its messages do once the door has judged them: the crews,
//! the questions waiting, the schedules, the profiles a start may name; and each message done by the app's own means, as if
//! pressed at the desk. Nothing here widens a tier or edits a profile, and whatever a phone signed is worked out again from
//! what stands now before it is done.

use std::collections::HashSet;

use neue_core::ai::crew::crew_fold::CrewSnapshot;
use neue_core::ai::crew::crew_form::{self, Fields};
use neue_core::ai::crew::crew_review::CrewWrite;
use neue_core::ai::crew::run_profile::{CLOCK, RunProfile};
use neue_core::ai::crew::schedules::{self, Schedule};
use neue_core::ai::feedback;
use neue_core::ai::remote::door_throttle;
use neue_core::ai::remote::remote_devices::RemoteDevice;
use neue_core::ai::remote::remote_feed::{self, Ask, Change, Crew, Profile, Question, RemoteFeed, Sched, Task};
use neue_core::ai::remote::remote_mail;
use neue_core::ai::remote::remote_messages::{self, Decide, RemoteMessage};
use neue_core::ai::swarm::keep::keep_journal::{self, JournalEntry};
use neue_core::ai::swarm::keep::keeper_calibration;
use neue_core::ai::swarm::swarm_feed::{self, CampaignCard, Row, SwarmFeed};
use neue_core::ai::tool_tiers::ASK;
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config, Map};

use super::{Files, mail_desk};

/// `RemoteDesk.AI_OFF`: said to a phone while the desk's assistant is off.
pub const AI_OFF: &str = "Ai is off on the desk: turn it on there, then try again.";
/// `RemoteDesk.LAST_MINUTES`: each profile's minutes as it was last started, in Ai's folder. The start dialog reads it too.
pub const LAST_MINUTES: &str = "run/start-minutes.json";

/// The Starts phones began here of late, each by what it was to do, with when; this desk's alone.
const STARTED: &str = "remote/started.json";
/// How long the same Start is not begun again: its first press may have come though its answer was lost (LATER 43).
const ONCE_MS: i64 = 10 * 60_000;

/// Said to a phone whose start comes while Ai answers something.
pub const BUSY: &str = "The desk is answering something now; try again when it is done.";

const SWARM_OFF: &str = "Heavy Swarm is off on the desk: turn it on there.";
const CHANGE_MOVED: &str = "That change is not the one your phone showed: open the review again.";
const CAMPAIGN_MOVED: &str = "That campaign is not as your phone showed it: open it again.";

/// A crew as the panel holds it.
#[derive(Debug, Clone)]
pub struct Live {
    /// The conversation that runs it.
    pub conversation: String,
    /// The conversation's title, when it is kept and has one.
    pub title: Option<String>,
    /// Its state, folded.
    pub crew: CrewSnapshot,
}

/// `Crews.TrayRow`: an agent's question that waits for the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    /// The crew's conversation.
    pub conversation: String,
    /// Its own id, made as it was asked.
    pub id: String,
    /// Which agent asks.
    pub who: String,
    /// What it would do.
    pub title: String,
    /// The rest of it.
    pub detail: String,
    /// How long all of it is where that was cut; 0 where it is whole.
    pub cut: i32,
}

/// The deck open in the builder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenDeck {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The web it belongs to.
    pub web: Option<String>,
}

/// The app at the desk, as a phone reaches it. Each is the means the desk's own controls use.
pub trait App: Send + Sync {
    /// Whether Ai is on.
    fn ai_on(&self) -> bool;

    /// The crews the panel shows.
    fn crews(&self) -> Vec<Live>;

    /// The questions waiting.
    fn waiting(&self) -> Vec<Waiting>;

    /// `TrayRow.reply(yes)`.
    fn reply(&self, question: &str, yes: bool);

    /// The schedules, each with whether it runs on this desk.
    fn schedules(&self) -> Vec<(Schedule, bool)>;

    /// `CrewSchedules.pause(id, paused)`.
    ///
    /// # Errors
    ///
    /// It was not kept.
    fn pause(&self, schedule: &str, paused: bool) -> Result<(), String>;

    /// `CrewSchedules.confirmFromRemote(id, print)`.
    ///
    /// # Errors
    ///
    /// It is not this desk's, or not as the phone was shown it.
    fn confirm(&self, schedule: &str, print: &str) -> Result<(), String>;

    /// The deck open in the builder, when it is a saved one.
    fn deck(&self) -> Option<OpenDeck>;

    /// The person's own address (the Lounge's); empty for none.
    fn address(&self) -> String;

    /// `Crews.stop(conversation)`.
    fn stop(&self, conversation: &str);

    /// `Crews.cancel(conversation, task)`.
    fn cancel(&self, conversation: &str, task: &str);

    /// `AiState.startCrew(brief, profile)`.
    ///
    /// # Errors
    ///
    /// Nothing was started: [`BUSY`] while Ai answers something, or why it cannot be.
    fn start(&self, brief: &str, profile: &RunProfile) -> Result<(), String>;

    /// `CrewReviews.of(conversation)`.
    fn reviews(&self, conversation: &str) -> Vec<CrewWrite>;

    /// `CrewReviews.keep(conversation, n)`.
    ///
    /// # Errors
    ///
    /// It was not kept.
    fn keep(&self, conversation: &str, n: i32) -> Result<(), String>;

    /// `CrewReviews.undo(conversation, n)`.
    ///
    /// # Errors
    ///
    /// It changed since.
    fn undo(&self, conversation: &str, n: i32) -> Result<(), String>;

    /// `FeedbackStore.tap(target, kind, via)`: whether it was marked.
    fn tap(&self, target: &str, kind: &str, via: &str) -> bool;

    /// The tray's questions that wait, as the phone is shown them.
    fn asks(&self) -> Vec<Ask>;

    /// The person's signed yes or no to one of them, by the phone called `device`: held to what stands, then done here.
    ///
    /// # Errors
    ///
    /// Why it was not taken.
    fn decide(&self, answer: &Decide, device: &str) -> Result<String, String>;

    /// Heavy Swarm, while its switch is on and it was started.
    fn swarm(&self) -> Option<&dyn Swarm>;
}

/// `Swarms`, as a phone reaches it. What each says is told to the phone as it is.
pub trait Swarm {
    /// `shownFeed()`: what was last read, never waited for.
    fn shown(&self) -> SwarmFeed;

    /// `feed()`: read now.
    fn feed(&self) -> SwarmFeed;

    /// `campaignIds()`, each with its `journal(id)`, whole.
    fn journals(&self) -> Vec<(String, Vec<JournalEntry>)>;

    /// `campaigns.campaign(id) != null`.
    fn has(&self, campaign: &str) -> bool;

    /// `agreeSigned`: checked against the row's print and written under the journal's lock.
    ///
    /// # Errors
    ///
    /// The row is gone, or not as the phone showed it.
    fn agree(&self, row: (&str, i32), device: &str, sampled: bool, print: &str) -> Result<String, String>;

    /// `reverse`: likewise, to kept or to undone.
    fn reverse(&self, row: (&str, i32), keep: bool, by: Reversed<'_>) -> String;

    /// `reverseBatch`: as many as the phone showed at once, or none.
    fn reverse_batch(&self, rows: (&str, &[i32]), keep: bool, sampled: &[i32], by: Reversed<'_>) -> String;

    /// `steer(campaign, deck, target, mark, words)`.
    fn steer(&self, campaign: &str, deck: &str, target: &str, mark: &str, words: &str) -> String;

    /// `route(campaign, order)`.
    fn route(&self, campaign: &str, order: &str) -> String;

    /// `cls(campaign, cls, op)`.
    fn class(&self, campaign: &str, class: &str, op: &str) -> String;

    /// `campaigns.resume`, `pause` or `stop`.
    ///
    /// # Errors
    ///
    /// It was not written down, so it is not so.
    fn go(&self, campaign: &str, to: Go) -> Result<(), String>;
}

/// Who reverses a decision, why, and what they were shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reversed<'a> {
    /// The phone, by its fingerprint's beginning.
    pub device: &'a str,
    /// The person's words.
    pub why: &'a str,
    /// Whether it was shown for a spot check; a batch says which apart.
    pub sampled: bool,
    /// What the phone signed: held to what stands, under the journal's lock.
    pub print: &'a str,
}

/// What a phone may tell a campaign to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Go {
    /// Go on.
    On,
    /// Wait.
    Pause,
    /// Stop.
    Stop,
}

/// The desk as its phones have it.
#[derive(Clone, Copy)]
pub struct RemoteDesk<'a> {
    app: &'a dyn App,
    files: &'a dyn Files,
    through: bool,
    now: i64,
}

/// `RemoteDesk.profiles`: the ones the desk's own start dialog offers.
#[must_use]
pub fn profiles() -> Vec<String> {
    crew_form::OFFERED.iter().map(ToString::to_string).collect()
}

/// `RemoteDesk.lastMinutes(ai)`.
#[must_use]
pub fn last_minutes(files: &dyn Files) -> Map<String, i32> {
    files.read(LAST_MINUTES).and_then(|text| kotlinx::decode(&text, &Config::DEFAULT).ok()).unwrap_or_default()
}

/// `RemoteDesk.remember(ai, profile)`: a profile's minutes kept as the phone's next, when its budget is a clock.
pub fn remember(files: &dyn Files, profile: &RunProfile) {
    if profile.budget.kind != CLOCK {
        return;
    }
    let mut all = last_minutes(files);
    match all.0.iter_mut().find(|(name, _)| *name == profile.name) {
        Some((_, minutes)) => *minutes = profile.budget.minutes,
        None => all.0.push((profile.name.clone(), profile.budget.minutes)),
    }
    if let Ok(text) = kotlinx::encode(&all, &Config::DEFAULT) {
        // Only what the phone offers first next time.
        let _ = files.write(LAST_MINUTES, Some(&text));
    }
}

/// One waiting question as the phone is shown it, with what a yes to it signs.
fn question(w: &Waiting) -> Question {
    let mut q = Question {
        conversation: w.conversation.clone(),
        id: w.id.clone(),
        who: w.who.clone(),
        title: w.title.clone(),
        detail: w.detail.clone(),
        print: String::new(),
        too_long: false,
        cut: w.cut,
    };
    q.print = remote_messages::print_question(&q);
    q
}

/// `RemoteDesk.change(conversation, w)`: one waiting change as the phone is shown it, with what its Keep or Undo signs.
#[must_use]
pub fn change(conversation: &str, w: &CrewWrite) -> Change {
    let summary = if !w.entries.is_empty() {
        format!("{} playbook entries", w.entries.len())
    } else if !w.added.is_empty() || !w.removed.is_empty() {
        format!("+{} \u{2212}{} entries", w.added.len(), w.removed.len())
    } else {
        "the file changed".to_string()
    };
    let mut c = Change {
        conversation: conversation.to_string(),
        n: w.n.to_string(),
        who: format!("{} ({})", w.role, w.task),
        on: format!("{} · {}", w.tool, w.resource),
        words: w.words.clone(),
        summary,
        outside: w.tainted(),
        print: String::new(),
        too_long: false,
    };
    c.print = remote_messages::print_change(&c);
    c
}

impl std::fmt::Debug for RemoteDesk<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RemoteDesk")
    }
}

impl<'a> RemoteDesk<'a> {
    /// The desk of `app`, its own files with it.
    #[must_use]
    pub fn new(app: &'a dyn App, files: &'a dyn Files) -> Self {
        Self { app, files, through: false, now: 0 }
    }

    /// Whether phones may come through the person's own door too (`RemoteDoor.doorEnd != null`), whose address they are told
    /// then and not otherwise.
    #[must_use]
    pub fn through(self, through: bool) -> Self {
        Self { through, ..self }
    }

    /// At `now`, by its door's clock.
    #[must_use]
    pub fn at(self, now: i64) -> Self {
        Self { now, ..self }
    }

    /// `feed()`: the desk now, as the phone is shown it.
    #[must_use]
    pub fn feed(&self) -> RemoteFeed {
        let live = self.app.crews();
        let minutes = last_minutes(self.files);
        let deck = self.app.deck();
        let reviews = live.iter().flat_map(|c| {
            let waits = self.app.reviews(&c.conversation).into_iter().filter(CrewWrite::pending);
            waits.map(|w| change(&c.conversation, &w)).collect::<Vec<_>>()
        });
        let schedules = self.app.schedules().into_iter().map(|(s, runs_here)| Sched {
            id: s.id.clone(),
            brief: s.brief.clone(),
            rhythm: schedules::rhythm_words(s.every_minutes),
            paused: s.paused,
            runs_here,
            print: schedules::print(&s),
            schedule: Some(s),
            too_long: false,
        });
        RemoteFeed {
            reviews: reviews.collect(),
            crews: live.iter().map(crew).collect(),
            questions: self.app.waiting().iter().map(question).collect(),
            schedules: schedules.collect(),
            profiles: profiles()
                .into_iter()
                .map(|name| Profile {
                    minutes: {
                        let kept = minutes.0.iter().find(|(k, _)| *k == name);
                        crew_form::minutes_for(&name, kept.map(|(_, m)| *m))
                    },
                    name,
                })
                .collect(),
            door: self.through.then(|| door_throttle::url(&self.app.address())).flatten().unwrap_or_default(),
            deck: deck.as_ref().map(|d| d.id.clone()).unwrap_or_default(),
            deck_name: deck.map(|d| d.name).unwrap_or_default(),
            swarm: self.app.swarm().and_then(|s| fitted(&s.shown())),
            asks: self.app.asks(),
            asks_more: 0,
        }
    }

    /// `apply(device, m)`: a message the door or the mail has judged, done, and what was done in words.
    ///
    /// # Errors
    ///
    /// Why nothing was. While Ai is off, nothing is.
    pub fn apply(&self, device: &RemoteDevice, m: &RemoteMessage) -> Result<String, String> {
        let app = self.app;
        if !app.ai_on() {
            return Err(AI_OFF.to_string());
        }
        match m {
            RemoteMessage::Answer(m) => {
                let row = app.waiting().into_iter().find(|w| w.id == m.question && w.conversation == m.conversation);
                let row = row.ok_or("That question is no longer waiting.")?;
                // What the phone showed is what a yes grants.
                if let Some(why) = remote_messages::not_as_shown(m, &question(&row)) {
                    return Err(why.to_string());
                }
                // To assume is no, said so: a phone's assumption never grants.
                let yes = m.reply == remote_messages::YES;
                if yes && row.cut > 0 {
                    return Err("Your phone was not shown all of it: say yes at your desk.".to_string());
                }
                app.reply(&row.id, yes);
                Ok(if yes { "Allowed." } else { "Not allowed." }.to_string())
            }
            RemoteMessage::Stop(m) => {
                if kotlin::is_blank(&m.task) {
                    app.stop(&m.conversation);
                } else {
                    app.cancel(&m.conversation, &m.task);
                }
                Ok("Stopping.".to_string())
            }
            RemoteMessage::Start(m) => self.start(m),
            RemoteMessage::Review(m) => {
                let w = self.shown(&m.conversation, &m.change, &m.print, true)?;
                if m.keep {
                    app.keep(&m.conversation, w.n)?;
                    return Ok("Kept.".to_string());
                }
                app.undo(&m.conversation, w.n).map(|()| "Undone.".to_string())
            }
            RemoteMessage::Feedback(m) => {
                let w = self.shown(&m.conversation, &m.change, &m.print, false)?;
                let via = format!("phone:{}", taken(&device.name, 60));
                if !app.tap(&feedback::crew(&m.conversation, w.n), &m.kind, &via) {
                    return Err("That could not be marked.".to_string());
                }
                Ok(format!("Marked {}.", remote_messages::feedback_words(&m.kind).unwrap_or(&m.kind)))
            }
            RemoteMessage::Schedule(m) => match m.op.as_str() {
                "pause" => {
                    app.pause(&m.id, true)?;
                    Ok("Paused.".to_string())
                }
                "resume" => {
                    app.pause(&m.id, false)?;
                    Ok("Resumed.".to_string())
                }
                _ => {
                    let done = app.confirm(&m.id, &m.print);
                    done.map(|()| "Confirmed to run on this desk.".to_string())
                }
            },
            RemoteMessage::Decide(m) => app.decide(m, &taken(&device.name, 60)),
            RemoteMessage::SwarmReverse(_)
            | RemoteMessage::SwarmReverseBatch(_)
            | RemoteMessage::SwarmSteer(_)
            | RemoteMessage::SwarmRoute(_)
            | RemoteMessage::SwarmClass(_)
            | RemoteMessage::SwarmStart(_) => swarm(app.swarm().ok_or(SWARM_OFF)?, &taken(&device.fingerprint, 16), m),
        }
    }

    /// A start the phone signed: its budget and its switch read as the desk's own dialog reads them.
    fn start(&self, m: &remote_messages::Start) -> Result<String, String> {
        let deck = self.app.deck();
        // The deck the phone showed and signed is the deck it works on.
        if let Some(why) = remote_messages::deck_refusal(m, deck.as_ref().map_or("", |d| &d.id)) {
            return Err(why.to_string());
        }
        let (id, web) = deck.map_or((None, None), |d| (Some(d.id), d.web));
        let fields = Fields {
            brief: m.brief.clone(),
            preset: m.profile.clone(),
            kind: CLOCK.to_string(),
            minutes: m.minutes.to_string(),
            dollars: String::new(),
            deck: id,
            deck_web: web,
            write_effects: ASK.to_string(),
            effects_cards: String::new(),
            inside_only: m.inside_only,
        };
        let profile = crew_form::read(&fields, false, false)?;
        let brief = kotlin::trim(&m.brief);
        let what = format!("{}\n{}\n{brief}", m.profile, m.deck);
        let mut started = self.started();
        if let Some((_, at)) = started.0.iter().find(|(was, _)| *was == what) {
            let title = taken(&brief.split_whitespace().collect::<Vec<_>>().join(" "), 80);
            let ago = match self.now.wrapping_sub(*at) / 60_000 {
                0 => "a moment ago".to_string(),
                1 => "a minute ago".to_string(),
                minutes => format!("{minutes} minutes ago"),
            };
            return Err(format!(
                "Your desk began this swarm {ago}: \u{201c}{title}\u{201d}, under '{}'. To begin another like it, change its words or \
                 wait ten minutes.",
                m.profile
            ));
        }
        self.app.start(&m.brief, &profile)?;
        started.0.push((what, self.now));
        // Not kept, a second press begins it again, as it always did.
        if let Ok(text) = kotlinx::encode(&started, &Config::DEFAULT) {
            let _ = self.files.write(STARTED, Some(&text));
        }
        let inside = if profile.inside_only { ", reading nothing from outside the app." } else { "." };
        Ok(format!("Started under '{}', for {} minutes{inside}", m.profile, m.minutes))
    }

    /// What phones began here within [`ONCE_MS`].
    fn started(&self) -> Map<String, i64> {
        let read = self.files.read(STARTED).and_then(|text| kotlinx::decode(&text, &Config::DEFAULT).ok());
        let mut all: Map<String, i64> = read.unwrap_or_default();
        all.0.retain(|(_, at)| (0..ONCE_MS).contains(&self.now.wrapping_sub(*at)));
        all
    }

    /// The change a phone names, still as it showed it; and still waiting, for one that would be decided.
    fn shown(&self, conversation: &str, n: &str, print: &str, waiting: bool) -> Result<CrewWrite, String> {
        let n = kotlin::to_int_or_null(n).ok_or("A change is named by its number.")?;
        let found = self.app.reviews(conversation).into_iter().find(|w| w.n == n);
        let w = found.ok_or("That change is not in this swarm's review.")?;
        if waiting && !w.pending() {
            return Err("That change is decided already.".to_string());
        }
        if change(conversation, &w).print != print {
            return Err(CHANGE_MOVED.to_string());
        }
        Ok(w)
    }
}

/// `take(n)`: a name's or a fingerprint's first `n` units, as the JVM writes them.
fn taken(text: &str, n: usize) -> String {
    char::decode_utf16(text.encode_utf16().take(n)).map(|c| c.unwrap_or('?')).collect()
}

/// What Heavy Swarm's feed is once it is made to fit.
fn fitted(feed: &SwarmFeed) -> Option<SwarmFeed> {
    swarm_feed::decode(Some(&swarm_feed::encode(feed).ok()?))
}

/// A journal in pages, the newest first.
fn journal(all: &[JournalEntry]) -> Vec<Vec<Row>> {
    let reversed: HashSet<i32> = all.iter().filter_map(|e| e.reverses).collect();
    let standing = keep_journal::standing(all);
    let rows: Vec<Row> = keep_journal::decisions(all)
        .map(|e| {
            let stands = standing.iter().find(|s| s.draft == e.draft).copied();
            swarm_feed::row(e, &keeper_calibration::of(e).id(), reversed.contains(&e.n), stands)
        })
        .collect();
    swarm_feed::pages(&rows)
}

/// The desk as its phones have it through sync: `remoteMailDesk`'s own part.
impl mail_desk::Desk for RemoteDesk<'_> {
    fn profiles(&self) -> Vec<String> {
        profiles()
    }

    fn apply(&mut self, device: &RemoteDevice, message: &RemoteMessage) -> Result<String, String> {
        RemoteDesk::apply(self, device, message)
    }

    /// The feed, Heavy Swarm's part read now: what the phone's line last read is empty at the first sync after a start.
    fn shown(&mut self) -> Vec<(String, String)> {
        if !self.app.ai_on() {
            return Vec::new();
        }
        let swarm = self.app.swarm();
        let mut feed = self.feed();
        feed.swarm = swarm.and_then(|s| fitted(&s.feed()));
        let mut out: Vec<_> =
            remote_feed::encode(&feed).ok().map(|text| (remote_mail::FEED.to_string(), text)).into_iter().collect();
        for (campaign, all) in swarm.map(Swarm::journals).unwrap_or_default() {
            for (k, page) in journal(&all).iter().enumerate() {
                out.extend(swarm_feed::encode_page(page).ok().map(|text| (swarm_feed::page_path(&campaign, k), text)));
            }
        }
        out
    }
}

fn crew(live: &Live) -> Crew {
    let title = live.title.clone().filter(|t| !kotlin::is_blank(t));
    let task = |t: &neue_core::ai::crew::crew_fold::TaskView| Task {
        id: t.id.clone(),
        role: t.role.clone(),
        state: format!("{:?}", t.state).to_ascii_lowercase(),
        progress: t.progress.clone(),
        report: t.report.clone(),
    };
    Crew {
        conversation: live.conversation.clone(),
        title: title.unwrap_or_else(|| live.conversation.clone()),
        tasks: live.crew.tasks.iter().map(task).collect(),
        over: live.crew.over,
        limit: live.crew.limit.clone().unwrap_or_default(),
    }
}

/// Heavy Swarm from the phone: what it signed is held to the journal or the campaign as it stands, before anything is done.
fn swarm(s: &dyn Swarm, device: &str, m: &RemoteMessage) -> Result<String, String> {
    let campaign = |id: &str, print: &str, none: String| -> Result<CampaignCard, String> {
        let card = s.feed().campaigns.into_iter().find(|c| c.id == id).ok_or(none)?;
        if card.print == print { Ok(card) } else { Err(CAMPAIGN_MOVED.to_string()) }
    };
    let none = |id: &str| format!("No campaign {id} on this desk.");
    match m {
        RemoteMessage::SwarmReverse(m) if m.to == "agree" => s.agree((&m.campaign, m.n), device, m.sampled, &m.print),
        RemoteMessage::SwarmReverse(m) => {
            let by = Reversed { device, why: &m.why, sampled: m.sampled, print: &m.print };
            Ok(s.reverse((&m.campaign, m.n), m.to == "keep", by))
        }
        RemoteMessage::SwarmReverseBatch(m) => {
            let by = Reversed { device, why: &m.why, sampled: false, print: &m.print };
            Ok(s.reverse_batch((&m.campaign, &m.ns), m.to == "keep", &m.sampled, by))
        }
        RemoteMessage::SwarmSteer(m) => {
            campaign(&m.campaign, &m.print, none(&m.campaign))?;
            Ok(s.steer(&m.campaign, &m.deck, &m.target, &m.mark, &m.words))
        }
        RemoteMessage::SwarmRoute(m) => {
            campaign(&m.campaign, &m.print, none(&m.campaign))?;
            Ok(s.route(&m.campaign, &m.order))
        }
        RemoteMessage::SwarmClass(m) => {
            if !s.has(&m.campaign) {
                return Err(none(&m.campaign));
            }
            let card = s.feed().classes.into_iter().find(|c| c.campaign == m.campaign && c.cls == m.cls);
            let card = card.ok_or_else(|| format!("No class {} in that campaign.", m.cls))?;
            if card.print != m.print {
                return Err("That class is not as your phone showed it: open it again. If this keeps happening, update Neue on your phone.".to_string());
            }
            Ok(s.class(&m.campaign, &m.cls, &m.op))
        }
        RemoteMessage::SwarmStart(m) => {
            campaign(&m.campaign, &m.print, "A campaign is saved on the desk before the phone starts it.".to_string())?;
            let (to, said) = match m.op.as_str() {
                "pause" => (Go::Pause, "Paused."),
                "stop" => (Go::Stop, "Stopped."),
                _ => (Go::On, "Running."),
            };
            s.go(&m.campaign, to)?;
            Ok(said.to_string())
        }
        _ => Err("Not a Heavy Swarm message.".to_string()),
    }
}
