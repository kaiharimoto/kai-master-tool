//! `core/ai/remote/RemoteMessages.kt`: what a paired phone may send the desk: answers, stops, starts, reviews and marks, never
//! a permission, a profile or a key. Whatever grants or changes anything is signed over what the phone showed, and the desk
//! works that out again.
//!
//! Parity lane: `remote-messages`.

use std::sync::LazyLock;

use super::remote_approval::{self, Approval, Asked, Nonces};
use super::remote_feed::{Change, Question};
use crate::ai::crew::crew_form::MAX_MINUTES;
use crate::ai::feedback::{GOOD, KINDS, NOT_GOOD, NOT_NOW};
use crate::ai::questions::asking::{ANSWER, MOST_OPEN};
use crate::ai::questions::telling;
use crate::ai::take;
use crate::duel::text::capital;
use crate::json::Element;
use crate::kotlin;
use crate::kotlin::regex::Regex;
use crate::kotlinx::{self, Config, Failure, Typed};
use crate::kotlinx_class;
use crate::sync::sha256;

kotlinx_class! {
    /// `RemoteMessage.Answer`: to a question in the tray. A yes grants, so it is signed over the question as it was shown.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Answer {
        /// The question's conversation.
        "conversation" => pub conversation: String,
        /// The question.
        "question" => pub question: String,
        /// [`YES`], [`NO`] or [`ASSUME`].
        "reply" => pub reply: String,
        /// The signature.
        "approval" => pub approval: Option<Approval> = None,
        /// The question as the phone showed it.
        "print" => pub print: String = String::new(),
    }
}

kotlinx_class! {
    /// `RemoteMessage.Stop`: a task, or a whole crew: it only ends work.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Stop {
        /// The crew's conversation.
        "conversation" => pub conversation: String,
        /// The task; empty for the crew.
        "task" => pub task: String = String::new(),
    }
}

kotlinx_class! {
    /// `RemoteMessage.Start`: a crew from a profile saved on the desk, by its name.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Start {
        /// The profile's name.
        "profile" => pub profile: String,
        /// What it is to do.
        "brief" => pub brief: String,
        /// Its budget.
        "minutes" => pub minutes: i32 = 0,
        /// The signature.
        "approval" => pub approval: Option<Approval> = None,
        /// The deck the phone was shown.
        "deck" => pub deck: String = String::new(),
        /// Its name.
        "deckName" => pub deck_name: String = String::new(),
        /// Nothing from outside the app.
        "insideOnly" => pub inside_only: bool = false,
    }
}

kotlinx_class! {
    /// `RemoteMessage.Review`: keep or undo one of a run's changes.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Review {
        /// The run's conversation.
        "conversation" => pub conversation: String,
        /// The change's number.
        "change" => pub change: String,
        /// Keep it, or undo it.
        "keep" => pub keep: bool,
        /// The signature.
        "approval" => pub approval: Option<Approval> = None,
        /// The change as the phone showed it.
        "print" => pub print: String = String::new(),
    }
}

kotlinx_class! {
    /// `RemoteMessage.Feedback`: the person's one-tap word on a change.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Feedback {
        /// The run's conversation.
        "conversation" => pub conversation: String,
        /// The change's number.
        "change" => pub change: String,
        /// Good, not good or not now.
        "kind" => pub kind: String,
        /// The signature.
        "approval" => pub approval: Option<Approval> = None,
        /// The change as the phone showed it.
        "print" => pub print: String = String::new(),
    }
}

kotlinx_class! {
    /// `RemoteMessage.Schedule`: pause, resume or confirm a standing schedule.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Schedule {
        /// Its id.
        "id" => pub id: String,
        /// One of [`SCHEDULE_OPS`].
        "op" => pub op: String,
        /// The schedule as the phone showed it.
        "print" => pub print: String = String::new(),
        /// The signature.
        "approval" => pub approval: Option<Approval> = None,
    }
}

kotlinx_class! {
    /// `RemoteMessage.SwarmReverse`: one decision of the advisor's reversed, or agreed with.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SwarmReverse {
        /// The campaign.
        "campaign" => pub campaign: String,
        /// The entry's number.
        "n" => pub n: i32,
        /// One of [`SWARM_TO`].
        "to" => pub to: String,
        /// The person's words.
        "why" => pub why: String = String::new(),
        /// The entry as the phone showed it.
        "print" => pub print: String = String::new(),
        /// The signature.
        "approval" => pub approval: Option<Approval> = None,
        /// Whether it was in the day's spot check.
        "sampled" => pub sampled: bool = false,
    }
}

kotlinx_class! {
    /// `RemoteMessage.SwarmReverseBatch`: up to [`SWARM_BATCH`] reversed at once.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SwarmReverseBatch {
        /// The campaign.
        "campaign" => pub campaign: String,
        /// The entries' numbers.
        "ns" => pub ns: Vec<i32>,
        /// Keep or undo.
        "to" => pub to: String,
        /// The person's words.
        "why" => pub why: String = String::new(),
        /// The entries as the phone showed them.
        "print" => pub print: String = String::new(),
        /// The signature.
        "approval" => pub approval: Option<Approval> = None,
        /// Those in the day's spot check.
        "sampled" => pub sampled: Vec<i32> = Vec::new(),
    }
}

kotlinx_class! {
    /// `RemoteMessage.SwarmSteer`: a mark on the guide.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SwarmSteer {
        /// The campaign.
        "campaign" => pub campaign: String,
        /// Its deck.
        "deck" => pub deck: String,
        /// What it is on.
        "target" => pub target: String,
        /// One of [`STEER_MARKS`].
        "mark" => pub mark: String,
        /// The person's words.
        "words" => pub words: String = String::new(),
        /// The campaign as the phone showed it.
        "print" => pub print: String = String::new(),
        /// The signature.
        "approval" => pub approval: Option<Approval> = None,
    }
}

kotlinx_class! {
    /// `RemoteMessage.SwarmRoute`: a failover order saved on the desk, by its name.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SwarmRoute {
        /// The campaign.
        "campaign" => pub campaign: String,
        /// The order's name.
        "order" => pub order: String,
        /// The campaign as the phone showed it.
        "print" => pub print: String = String::new(),
        /// The signature.
        "approval" => pub approval: Option<Approval> = None,
    }
}

kotlinx_class! {
    /// `RemoteMessage.SwarmClass`: a calibration class paused or resumed.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SwarmClass {
        /// The campaign.
        "campaign" => pub campaign: String,
        /// The class.
        "cls" => pub cls: String,
        /// One of [`CLASS_OPS`].
        "op" => pub op: String,
        /// The class as the phone showed it.
        "print" => pub print: String = String::new(),
        /// The signature.
        "approval" => pub approval: Option<Approval> = None,
    }
}

kotlinx_class! {
    /// `RemoteMessage.SwarmStart`: a campaign saved on the desk started, paused or stopped.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SwarmStart {
        /// The campaign.
        "campaign" => pub campaign: String,
        /// One of [`CAMPAIGN_OPS`].
        "op" => pub op: String = "start".to_string(),
        /// The campaign as the phone showed it.
        "print" => pub print: String = String::new(),
        /// The signature.
        "approval" => pub approval: Option<Approval> = None,
    }
}

kotlinx_class! {
    /// The person's yes or no to a question of the tray (IMPROVEMENTS 126): Rust's own. Both are signed.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Decide {
        /// The question's deck.
        "deck" => pub deck: String,
        /// Its id.
        "id" => pub id: String,
        /// Yes, or no.
        "yes" => pub yes: bool,
        /// The person's words.
        "why" => pub why: String = String::new(),
        /// The question as the phone showed it.
        "print" => pub print: String = String::new(),
        /// The signature.
        "approval" => pub approval: Option<Approval> = None,
        /// Where several were asked at once, each that stood in the list: its id, a `/`, and the print of what was shown of it. The yes or the no is to
        /// these and to nothing else.
        "parts" => pub parts: Vec<String> = Vec::new(),
    }
}

/// Declares [`RemoteMessage`]: each kind with its `"type"`, and whether it carries an approval.
macro_rules! messages {
    ($( $(#[$meta:meta])* $kind:ident = $serial:literal ),* $(,)?) => {
        /// `RemoteMessage`.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum RemoteMessage {
            $( $(#[$meta])* $kind($kind), )*
        }

        impl Typed for RemoteMessage {
            fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
                let (kind, rest, config) = kotlinx::discriminated(element, config)?;
                match kind.as_str() {
                    $( $serial => Ok(Self::$kind(Typed::read(&rest, &config)?)), )*
                    other => Err(Failure::new(format!("no message of the kind {other}"))),
                }
            }

            fn write(&self, config: &Config) -> Result<Element, Failure> {
                match self {
                    $( Self::$kind(m) => kotlinx::with_discriminator($serial, m.write(config)?, config), )*
                }
            }

            fn same(&self, other: &Self) -> bool {
                self == other
            }

            fn samples<M: kotlinx::samples::Maker>(maker: &mut M) -> Vec<Element> {
                crate::kotlinx_kinds!(maker, $( $serial: $kind ),*)
            }
        }
    };
}

messages! {
    /// `Answer`.
    Answer = "answer",
    /// `Stop`.
    Stop = "stop",
    /// `Start`.
    Start = "start",
    /// `Review`.
    Review = "review",
    /// `Feedback`.
    Feedback = "feedback",
    /// `Schedule`.
    Schedule = "schedule",
    /// `SwarmReverse`.
    SwarmReverse = "swarm-reverse",
    /// `SwarmReverseBatch`.
    SwarmReverseBatch = "swarm-reverse-batch",
    /// `SwarmSteer`.
    SwarmSteer = "swarm-steer",
    /// `SwarmRoute`.
    SwarmRoute = "swarm-route",
    /// `SwarmClass`.
    SwarmClass = "swarm-class",
    /// `SwarmStart`.
    SwarmStart = "swarm-start",
    /// `Decide`.
    Decide = "decide",
}

/// `RemoteMessages.YES`.
pub const YES: &str = "yes";
/// `RemoteMessages.NO`.
pub const NO: &str = "no";
/// `RemoteMessages.ASSUME`.
pub const ASSUME: &str = "assume";
/// `RemoteMessages.REPLIES`.
pub const REPLIES: &[&str] = &[YES, NO, ASSUME];
/// `RemoteMessages.SCHEDULE_OPS`.
pub const SCHEDULE_OPS: &[&str] = &["pause", "resume", "confirm"];
/// `RemoteMessages.SWARM_TO`.
pub const SWARM_TO: &[&str] = &["keep", "undo", "agree"];
/// `RemoteMessages.STEER_MARKS`.
pub const STEER_MARKS: &[&str] = &["PRIORITY", "DEEPER", "QUESTION", "WRONG", "ENOUGH"];
/// `RemoteMessages.CLASS_OPS`.
pub const CLASS_OPS: &[&str] = &["pause", "resume"];
/// `RemoteMessages.CAMPAIGN_OPS`.
pub const CAMPAIGN_OPS: &[&str] = &["start", "pause", "stop"];
/// `RemoteMessages.SWARM_BATCH`.
pub const SWARM_BATCH: usize = 20;
/// `RemoteMessages.UNKNOWN_KIND`.
pub const UNKNOWN_KIND: &str = "a message of a kind this desk does not read: update Neue on the desk";
/// `RemoteMessages.NOT_KNOWN`: said on the phone when a message left it and no answer came: the desk may still have done it.
pub const NOT_KNOWN: &str =
    "Not known: this was sent, and the desk did not say what came of it. Look at your desk before you send it again.";
/// `RemoteMessages.MOST`: the most a message may be, in characters.
pub const MOST: usize = 8_000;
/// `RemoteMessages.INSIDE_ONLY`: what a Start that reads nothing outside adds to the id it signs.
pub const INSIDE_ONLY: &str = "/inside";

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// `RemoteMessages.unreadable(text)`: why it did not decode, in words.
#[must_use]
pub fn unreadable(text: &str) -> &'static str {
    static KIND: LazyLock<Regex> = LazyLock::new(|| Regex::new("\"type\"\\s*:\\s*\"[a-z-]+\"", false));
    if kotlin::length(text) <= MOST && KIND.contains_match_in(text) {
        UNKNOWN_KIND
    } else {
        "not a message the desk reads"
    }
}

/// `RemoteMessages.encode(m)`.
///
/// # Errors
///
/// Never, for what these classes hold.
pub fn encode(m: &RemoteMessage) -> Result<String, Failure> {
    kotlinx::encode(m, &JSON)
}

/// `RemoteMessages.decode(text)`: none for one too long, unreadable, or of a kind this build does not know.
#[must_use]
pub fn decode(text: &str) -> Option<RemoteMessage> {
    if kotlin::length(text) > MOST { None } else { kotlinx::decode(text, &JSON).ok() }
}

/// `RemoteMessages.FEEDBACK_WORDS`: a tap in words.
#[must_use]
pub fn feedback_words(kind: &str) -> Option<&'static str> {
    match kind {
        GOOD => Some("good"),
        NOT_GOOD => Some("not good"),
        NOT_NOW => Some("not now"),
        _ => None,
    }
}

/// What was asked, at the end of a prompt: a question mark alone when nothing was.
fn about(before: &str, asked: &str, most: usize) -> String {
    let asked = take(kotlin::trim(asked), most);
    if kotlin::is_blank(&asked) { "?".to_string() } else { format!("{before}{asked}?") }
}

/// `RemoteMessages.words(m, name, asked)`: what the phone's prompt says before a grant is signed, the message's own words with
/// what was shown; none for one that grants nothing.
#[must_use]
pub fn words(m: &RemoteMessage, name: &str, asked: &str) -> Option<String> {
    Some(match m {
        RemoteMessage::Answer(m) => {
            if m.reply != YES {
                return None;
            }
            let own = format!("Say yes to {name}'s question");
            let asked = if kotlin::is_blank(asked) { &own } else { asked };
            let asked = take(kotlin::trim(asked), 200);
            if asked.ends_with('?') { asked } else { asked + "?" }
        }
        RemoteMessage::Stop(_) => return None,
        RemoteMessage::Start(m) => {
            let on = if kotlin::is_blank(&m.deck_name) {
                String::new()
            } else {
                format!(" on {}", take(kotlin::trim(&m.deck_name), 80))
            };
            let inside = if m.inside_only { ", reading nothing from outside the app" } else { "" };
            let brief = kotlin::trim(&m.brief);
            format!("Start a swarm under '{}' for {} minutes{on}{inside}: {brief}?", m.profile, m.minutes)
        }
        RemoteMessage::Review(m) => {
            format!("{} this change of {name}'s{}", if m.keep { "Keep" } else { "Undo" }, about(": ", asked, 160))
        }
        RemoteMessage::Feedback(m) => {
            let tap = feedback_words(&m.kind).unwrap_or("?");
            format!("Mark this change of {name}'s {tap}{}", about(": ", asked, 160))
        }
        RemoteMessage::Schedule(m) => match m.op.as_str() {
            "pause" => "Pause this schedule?".to_string(),
            "resume" => "Resume this schedule?".to_string(),
            _ => {
                let card = kotlin::trim(asked);
                let card = if card.is_empty() { String::new() } else { format!("\n{card}") };
                format!("Confirm this schedule to run on the desk?{card}")
            }
        },
        RemoteMessage::SwarmReverse(m) => {
            let does = match m.to.as_str() {
                "keep" => "Keep this",
                "agree" => "Agree with the advisor on this",
                _ => "Undo this",
            };
            format!("{does}{}", about(": ", asked, 200))
        }
        RemoteMessage::SwarmReverseBatch(m) => {
            let does = if m.to == "keep" { "Keep" } else { "Undo" };
            let asked = take(kotlin::trim(asked), 1_600);
            let asked = if kotlin::is_blank(&asked) { "?".to_string() } else { format!(":\n{asked}") };
            format!("{does} these {}{asked}", m.ns.len())
        }
        RemoteMessage::SwarmSteer(m) => {
            let said = about(": ", &m.words, 300);
            format!("Mark {} {}{said}", take(&m.target, 80), kotlin::lowercase(&m.mark))
        }
        RemoteMessage::SwarmRoute(m) => format!("Use the order '{}' for this campaign?", take(&m.order, 60)),
        RemoteMessage::SwarmClass(m) => format!("{} the advisor's {}?", capital(&m.op), take(&m.cls, 60)),
        RemoteMessage::SwarmStart(m) => format!("{} the campaign{}", capital(&m.op), about(" ", asked, 200)),
        RemoteMessage::Decide(m) => {
            let asked = take(kotlin::trim(asked), 1_600);
            format!("Say {} to this?\n{asked}", if m.yes { "yes" } else { "no" })
        }
    })
}

/// "id/print", neither of them empty and nothing of the lines they are signed in.
fn named(part: &str) -> bool {
    let mut two = part.split('/').map(|p| !kotlin::is_blank(p) && !p.contains('\n'));
    two.next() == Some(true) && two.next() == Some(true) && two.next().is_none()
}

/// `RemoteMessages.print(c)`: a change as the phone is shown it.
#[must_use]
pub fn print_change(c: &Change) -> String {
    let outside = c.outside.to_string();
    sha256::hex_text(&[c.conversation.as_str(), &c.n, &c.who, &c.on, &c.summary, &c.words, &outside].join("\n"))
}

/// `RemoteMessages.print(q)`: a question as the phone is shown it.
#[must_use]
pub fn print_question(q: &Question) -> String {
    let cut = (q.cut > 0).then(|| q.cut.to_string());
    let all = [q.conversation.as_str(), &q.id, &q.who, &q.title, &q.detail].into_iter().chain(cut.as_deref());
    sha256::hex_text(&all.collect::<Vec<_>>().join("\n"))
}

/// `RemoteMessages.deckRefusal(m, open)`: the phone signed another deck than the one open.
#[must_use]
pub fn deck_refusal(m: &Start, open: &str) -> Option<&'static str> {
    (m.deck != open).then_some("The deck open on your desk changed since your phone showed it: open your desk again.")
}

/// `RemoteMessages.notAsShown(m, live)`: a yes signed over another question than the one the desk holds now.
#[must_use]
pub fn not_as_shown(m: &Answer, live: &Question) -> Option<&'static str> {
    (m.reply == YES && print_question(live) != m.print)
        .then_some("That question is not the one your phone showed: open your desk again.")
}

fn numbers(ns: &[i32]) -> String {
    ns.iter().map(ToString::to_string).collect::<Vec<_>>().join(",")
}

/// `RemoteMessages.approves(m)`: what a message's approval signs, its kind and the id it is about; none for one that needs
/// none.
#[must_use]
pub fn approves(m: &RemoteMessage) -> Option<(&'static str, String)> {
    let hash = sha256::hex_text;
    Some(match m {
        RemoteMessage::Answer(m) => {
            if m.reply != YES {
                return None;
            }
            ("answer", format!("{}/{}/{}", m.conversation, m.question, m.print))
        }
        RemoteMessage::Stop(_) => return None,
        RemoteMessage::Start(m) => {
            let inside = if m.inside_only { INSIDE_ONLY } else { "" };
            ("start", format!("{}/{}/{}/{}{inside}", m.profile, m.minutes, hash(&m.brief), hash(&m.deck)))
        }
        RemoteMessage::Review(m) => {
            let does = if m.keep { "keep" } else { "undo" };
            ("review", format!("{}/{}/{does}/{}", m.conversation, m.change, m.print))
        }
        RemoteMessage::Feedback(m) => ("feedback", format!("{}/{}/{}/{}", m.conversation, m.change, m.kind, m.print)),
        RemoteMessage::Schedule(m) => ("schedule", format!("{}/{}/{}", m.id, m.op, m.print)),
        RemoteMessage::SwarmReverse(m) => {
            let sampled = if m.sampled { "/sampled" } else { "" };
            ("swarm-reverse", format!("{}/{}/{}/{}/{}{sampled}", m.campaign, m.n, m.to, m.print, hash(&m.why)))
        }
        RemoteMessage::SwarmReverseBatch(m) => {
            let sampled =
                if m.sampled.is_empty() { String::new() } else { format!("/sampled:{}", numbers(&m.sampled)) };
            let ns = numbers(&m.ns);
            ("swarm-reverse-batch", format!("{}/{ns}/{}/{}/{}{sampled}", m.campaign, m.to, m.print, hash(&m.why)))
        }
        RemoteMessage::SwarmSteer(m) => {
            let (deck, target, words) = (hash(&m.deck), hash(&m.target), hash(&m.words));
            ("swarm-steer", format!("{}/{deck}/{target}/{}/{words}/{}", m.campaign, m.mark, m.print))
        }
        RemoteMessage::SwarmRoute(m) => ("swarm-route", format!("{}/{}/{}", m.campaign, hash(&m.order), m.print)),
        RemoteMessage::SwarmClass(m) => {
            ("swarm-class", format!("{}/{}/{}/{}", m.campaign, hash(&m.cls), m.op, m.print))
        }
        RemoteMessage::SwarmStart(m) => ("swarm-start", format!("{}/{}/{}", m.campaign, m.op, m.print)),
        RemoteMessage::Decide(m) => {
            let word = if m.yes { YES } else { NO };
            let parts =
                if m.parts.is_empty() { String::new() } else { format!("/several:{}", hash(&m.parts.join("\n"))) };
            ("decide", format!("{}/{}/{word}/{}/{}{parts}", hash(&m.deck), m.id, m.print, hash(&m.why)))
        }
    })
}

/// `RemoteMessages.ambiguity(m)`: why its signed id could be read two ways: its parts are joined by a `/`, so none of them may
/// hold one.
#[must_use]
pub fn ambiguity(m: &RemoteMessage) -> Option<&'static str> {
    let parts: Vec<&String> = match m {
        RemoteMessage::Answer(m) => vec![&m.conversation, &m.question, &m.print],
        RemoteMessage::Review(m) => vec![&m.conversation, &m.change, &m.print],
        RemoteMessage::Schedule(m) => vec![&m.id, &m.op, &m.print],
        RemoteMessage::Feedback(m) => vec![&m.conversation, &m.change, &m.kind, &m.print],
        RemoteMessage::Start(_) | RemoteMessage::Stop(_) => Vec::new(),
        RemoteMessage::SwarmReverse(m) => vec![&m.campaign, &m.to, &m.print],
        RemoteMessage::SwarmReverseBatch(m) => vec![&m.campaign, &m.to, &m.print],
        RemoteMessage::SwarmSteer(m) => vec![&m.campaign, &m.mark, &m.print],
        RemoteMessage::SwarmRoute(m) => vec![&m.campaign, &m.print],
        RemoteMessage::SwarmClass(m) => vec![&m.campaign, &m.op, &m.print],
        RemoteMessage::SwarmStart(m) => vec![&m.campaign, &m.op, &m.print],
        RemoteMessage::Decide(m) => vec![&m.id, &m.print],
    };
    parts.iter().any(|p| p.contains('/')).then_some("an id in a signed message holds a '/'")
}

fn approval(m: &RemoteMessage) -> Option<&Approval> {
    match m {
        RemoteMessage::Answer(m) => m.approval.as_ref(),
        RemoteMessage::Stop(_) => None,
        RemoteMessage::Start(m) => m.approval.as_ref(),
        RemoteMessage::Review(m) => m.approval.as_ref(),
        RemoteMessage::Feedback(m) => m.approval.as_ref(),
        RemoteMessage::Schedule(m) => m.approval.as_ref(),
        RemoteMessage::SwarmReverse(m) => m.approval.as_ref(),
        RemoteMessage::SwarmReverseBatch(m) => m.approval.as_ref(),
        RemoteMessage::SwarmSteer(m) => m.approval.as_ref(),
        RemoteMessage::SwarmRoute(m) => m.approval.as_ref(),
        RemoteMessage::SwarmClass(m) => m.approval.as_ref(),
        RemoteMessage::SwarmStart(m) => m.approval.as_ref(),
        RemoteMessage::Decide(m) => m.approval.as_ref(),
    }
}

/// `RemoteMessages.refusal(m, device, publicKey, profiles, nonces, now, check)`: why the desk refuses it; none, and it is
/// applied under the supervisor's own rules.
#[must_use]
pub fn refusal(m: &RemoteMessage, profiles: &[String], nonces: &mut Nonces, asked: &Asked<'_>) -> Option<String> {
    if let Some(why) = shape(m, profiles) {
        return Some(why);
    }
    let (kind, id) = approves(m)?;
    remote_approval::refusal(approval(m), kind, &id, nonces, asked).map(str::to_string)
}

/// Whether a change is named by its number.
fn numbered(change: &str) -> bool {
    kotlin::to_int_or_null(change).is_some_and(|n| n > 0)
}

const BY_NUMBER: &str = "a change is named by its number";
const LONG_WHY: &str = "say why in 600 characters or fewer";

/// `RemoteMessages.shape(m, profiles)`: why it is refused by its shape alone, whatever carried it: the door's messages and
/// sync's letters both start here.
#[must_use]
pub fn shape(m: &RemoteMessage, profiles: &[String]) -> Option<String> {
    let known = |set: &[&str], word: &str| set.contains(&word);
    let unsigned = |print: &str| kotlin::is_blank(print);
    let first = |checks: &[(bool, &'static str)]| checks.iter().find(|(wrong, _)| *wrong).map(|(_, why)| *why);
    let why = match m {
        RemoteMessage::Answer(m) => first(&[
            (!known(REPLIES, &m.reply), "an answer is yes, no or assume"),
            (
                m.reply == YES && unsigned(&m.print),
                "a yes is signed as the phone showed the question: update Neue on the phone",
            ),
        ]),
        RemoteMessage::Stop(_) => None,
        RemoteMessage::Start(m) => {
            if !profiles.contains(&m.profile) {
                return Some(format!(
                    "no profile called '{}' is saved on the desk: a profile is chosen there, never sent",
                    m.profile
                ));
            }
            if !kotlin::is_blank(&m.brief) && !(1..=MAX_MINUTES).contains(&m.minutes) {
                return Some(format!("a swarm from the phone runs for 1 to {MAX_MINUTES} minutes"));
            }
            first(&[(kotlin::is_blank(&m.brief), "a swarm needs a brief")])
        }
        RemoteMessage::Review(m) => first(&[
            (!numbered(&m.change), BY_NUMBER),
            (unsigned(&m.print), "a change is signed as the phone showed it: update Neue on the phone"),
        ]),
        RemoteMessage::Schedule(m) => {
            first(&[(!known(SCHEDULE_OPS, &m.op), "a schedule is paused, resumed or confirmed from the phone")])
        }
        RemoteMessage::Feedback(m) => first(&[
            (!known(KINDS, &m.kind), "feedback is good, not good or not now"),
            (!numbered(&m.change), BY_NUMBER),
            (unsigned(&m.print), "feedback is signed as the phone showed the change"),
        ]),
        RemoteMessage::SwarmReverse(m) => first(&[
            (!known(SWARM_TO, &m.to), "a decision is kept, undone or agreed with"),
            (m.n <= 0, "a decision is named by its number"),
            (unsigned(&m.print), "a decision is signed as the phone showed it"),
            (kotlin::length(&m.why) > 600, LONG_WHY),
        ]),
        RemoteMessage::SwarmReverseBatch(m) => {
            let twice = m.ns.iter().enumerate().any(|(i, n)| m.ns[..i].contains(n));
            first(&[
                (!known(&["keep", "undo"], &m.to), "decisions are reversed to keep or undo"),
                (m.ns.is_empty() || m.ns.len() > SWARM_BATCH, "a batch is 1 to 20 decisions"),
                (twice || m.ns.iter().any(|n| *n <= 0), "each decision of a batch once, by its number"),
                (unsigned(&m.print), "a batch is signed as the phone showed it"),
                (kotlin::length(&m.why) > 600, LONG_WHY),
            ])
        }
        RemoteMessage::SwarmSteer(m) => first(&[
            (!known(STEER_MARKS, &m.mark), "a mark is priority, deeper, question, wrong or enough"),
            (kotlin::is_blank(&m.target) || kotlin::length(&m.target) > 200, "a mark names what it is on"),
            (kotlin::length(&m.words) > 2_000, "a mark's words are at most 2,000 characters"),
            (unsigned(&m.print), "a mark is signed as the phone showed it"),
        ]),
        RemoteMessage::SwarmRoute(m) => first(&[
            (
                kotlin::is_blank(&m.order) || kotlin::length(&m.order) > 60,
                "an order is named as it is saved on the desk",
            ),
            (unsigned(&m.print), "an order is signed as the phone showed it"),
        ]),
        RemoteMessage::SwarmClass(m) => first(&[
            (!known(CLASS_OPS, &m.op), "a class is paused or resumed"),
            (unsigned(&m.print), "a class is signed as the phone showed it"),
        ]),
        RemoteMessage::SwarmStart(m) => first(&[
            (!known(CAMPAIGN_OPS, &m.op), "a campaign is started, paused or stopped from the phone"),
            (unsigned(&m.print), "a campaign is signed as the phone showed it"),
        ]),
        RemoteMessage::Decide(m) => first(&[
            (
                (m.id == telling::SEVERAL) == m.parts.is_empty()
                    || m.parts.len() > MOST_OPEN
                    || !m.parts.iter().all(|p| named(p)),
                "an answer to several names each as the phone showed it",
            ),
            (unsigned(&m.print) || kotlin::is_blank(&m.id), "a yes or a no is signed as the phone showed the question"),
            (kotlin::length(&m.why) > ANSWER, "your words with an answer are at most 2,000 characters"),
        ]),
    };
    why.or_else(|| ambiguity(m)).map(str::to_string)
}
