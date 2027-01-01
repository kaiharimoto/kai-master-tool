//! Claude's seat at a Heavy Swarm campaign (improvement 130): who decided what of one, read off its own log, and what of it Claude
//! may do for the person without taking back a word of theirs.
//!
//! A campaign's log names nobody. A line of the person's has no reason, or the start card's words; the app's code gives one of its
//! own; and Claude's is led by [`operator_words::LEAD`], so that nothing new is stored and an older build shows whose it is. What
//! only narrows is never held: a pause can always be gone on from. An end cannot, so one the person is running is theirs to end.

use super::decision_log::{CAMPAIGN, DecidedWho, Decision, recent, refused};
use super::operator_codes;
use super::operator_lock::Refusal;
use crate::ai::operator_words;
use crate::ai::swarm::campaign::{Campaign, START_WORDS};
use crate::ai::swarm::campaign_log::{CampaignEntry, kinds};
use crate::ai::swarm::steer::{DEEPER, ENOUGH, LIFT, PRIORITY, QUESTION};
use crate::kotlin;

/// What a state's line came to, as a decision says it.
const STARTED: &str = "started";
const PAUSED: &str = "paused";
const GOES_ON: &str = "goes on";
const ENDED: &str = "ended";

/// How the app's own code says that nobody could do a campaign's work: the one pause of its own that Claude may go on from.
const NOBODY: &str = "paused: ";

/// How long Claude leaves a campaign that nobody could work just after it went on with it, and a deck whose campaign it ended.
const AGAIN_MS: i64 = 6 * 3_600_000;

/// The marks Claude may put on a part. A WRONG is the person's word against the playbook, and never Claude's.
pub const MARKS: &[&str] = &[PRIORITY, DEEPER, QUESTION, ENOUGH, LIFT];

/// A campaign as it stands, with its whole log.
#[derive(Debug, Clone, Copy)]
pub struct Stands<'a> {
    /// It.
    pub campaign: &'a Campaign,
    /// Its log.
    pub log: &'a [CampaignEntry],
    /// The log's place under the data folder.
    pub source: &'a str,
}

/// Whose a line of a campaign's log is.
fn who(e: &CampaignEntry) -> DecidedWho {
    if operator_words::is_led(&e.why) {
        DecidedWho::Claude
    } else if e.kind == kinds::STEER || kotlin::is_blank(&e.why) || e.why == START_WORDS {
        DecidedWho::Person
    } else {
        DecidedWho::Code
    }
}

/// `words` as a line of Claude's says them in a campaign's log.
#[must_use]
pub fn led(words: &str) -> String {
    operator_words::led(kotlin::trim(words))
}

/// What was decided of a campaign, in the order of its log: that it began, was paused, went on or ended, and each mark on a part.
#[must_use]
pub fn decisions(of: &Stands<'_>) -> Vec<Decision> {
    let one = |e: &CampaignEntry| {
        let c = of.campaign;
        let (outcome, about) = match e.kind.as_str() {
            kinds::MADE => (STARTED.to_string(), String::new()),
            kinds::PAUSED => (PAUSED.to_string(), String::new()),
            kinds::RESUMED => (GOES_ON.to_string(), String::new()),
            kinds::STOPPED => (ENDED.to_string(), String::new()),
            kinds::STEER => (kotlin::lowercase(&e.part), format!("/{}", e.target)),
            _ => return None,
        };
        Some(Decision {
            at: e.at,
            kind: CAMPAIGN,
            subject: format!("campaign:{}{about}", c.id),
            what: if about.is_empty() { c.name.clone() } else { format!("{}, {}", c.name, e.target) },
            outcome,
            who: who(e),
            source: of.source.to_string(),
            id: format!("#{}", e.n),
            reason: String::new(),
            ops: Vec::new(),
            value: None,
            print: None,
            deck: c.deck.clone(),
        })
    };
    of.log.iter().filter_map(one).collect()
}

/// What was decided of the campaign itself, its marks left out.
fn states(of: &Stands<'_>) -> Vec<Decision> {
    let own = format!("campaign:{}", of.campaign.id);
    decisions(of).into_iter().filter(|d| d.subject == own).collect()
}

fn no(words: String) -> Refusal {
    Refusal { code: operator_codes::LAW, words }
}

/// The person's last word on the campaign itself within the thirty days, whatever was done to it since.
fn theirs(of: &Stands<'_>, now: i64) -> Option<Decision> {
    states(of).into_iter().rfind(|d| recent(d, now))
}

/// Why Claude may not begin a campaign on `deck`: the person's last word on any there, within the thirty days, was that it ended
/// or paused, whoever ended it after; or Claude ended the last one itself just now, and a new one's empty log would take up
/// everything that rested in it.
#[must_use]
pub fn starting(deck: &str, all: &[Stands<'_>], now: i64) -> Option<Refusal> {
    let its = || all.iter().filter(|of| of.campaign.deck == deck);
    let last = its().filter_map(|of| theirs(of, now)).max_by_key(|d| d.at);
    if let Some(last) = last.filter(|d| [ENDED, PAUSED].contains(&d.outcome.as_str())) {
        return Some(refused(&last, now, "Starting a campaign on this deck"));
    }
    let last = its().filter_map(|of| states(of).pop()).max_by_key(|d| d.at)?;
    let mine = last.outcome == ENDED && last.who == DecidedWho::Claude;
    (mine && now.wrapping_sub(last.at) < AGAIN_MS).then(|| {
        no("You ended this deck's campaign less than six hours ago. A new one would only take up again what rested in it: wait, or ask the owner (desk_note).".to_string())
    })
}

/// Why Claude may not go on with a paused campaign on this `desk`: the person paused it within the thirty days, whoever paused it
/// again since; it is another desk's, or came back with a backup, and waits for their own Go on; or it does not wait.
#[must_use]
pub fn going_on(of: &Stands<'_>, desk: &str, now: i64) -> Option<Refusal> {
    let states = states(of);
    let last = states.last().filter(|d| d.outcome == PAUSED);
    let Some(last) = last else { return Some(no("It is not paused: there is nothing to go on with.".to_string())) };
    let since = states.iter().rposition(|d| d.outcome != PAUSED).map_or(0, |at| at + 1);
    if let Some(theirs) = states[since..].iter().rev().find(|d| d.outcome == PAUSED && recent(d, now)) {
        return Some(refused(theirs, now, "Going on with this campaign"));
    }
    let nobody = of.log.iter().rfind(|e| e.kind == kinds::PAUSED).is_some_and(|e| e.why.starts_with(NOBODY));
    let mine = states.iter().rfind(|d| d.outcome == GOES_ON && d.who == DecidedWho::Claude);
    if nobody && mine.is_some_and(|d| now.wrapping_sub(d.at) < AGAIN_MS) {
        return Some(no("You went on with it less than six hours ago, and it came to the same: nobody could do its work. Look at why it paused (desk_runs), and tell the owner (desk_note).".to_string()));
    }
    let waits = last.who == DecidedWho::Code && !nobody;
    (waits || of.campaign.desk != desk).then(|| {
        no("This campaign waits for the owner's own Go on: it was made on another desk, or came back with a backup. Ask the owner (desk_note)."
            .to_string())
    })
}

/// Why Claude may not end a campaign for good: the person started it, went on with it or paused it within the thirty days.
#[must_use]
pub fn ending(of: &Stands<'_>, now: i64) -> Option<Refusal> {
    let mut why = refused(&theirs(of, now)?, now, "Ending this campaign for good");
    why.words.push_str(" A pause holds it as it is, and is yours to make.");
    Some(why)
}

/// Why Claude may not put `mark` on `target`: it is not one of [`MARKS`], or the person marked that part otherwise within the thirty
/// days.
#[must_use]
pub fn marking(of: &Stands<'_>, target: &str, mark: &str, now: i64) -> Option<Refusal> {
    if !MARKS.contains(&mark) {
        return Some(no(format!(
            "'{mark}' is no mark of yours: {}. That something in the playbook is wrong is the owner's own word.",
            MARKS.join(", ")
        )));
    }
    let own = format!("campaign:{}/{target}", of.campaign.id);
    let last = decisions(of).into_iter().rfind(|d| d.subject == own)?;
    (last.outcome != kotlin::lowercase(mark) && recent(&last, now))
        .then(|| refused(&last, now, &format!("Marking this part {}", kotlin::lowercase(mark))))
}
