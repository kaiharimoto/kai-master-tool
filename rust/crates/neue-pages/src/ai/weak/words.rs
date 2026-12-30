//! What is weak, in words. A line says what was lost, what it is about, how many of how many, and in how long.

use neue_core::ai::ai_modes;
use neue_core::ai::better::weak::{About, Absent, Cost, Group, Kind, Weak};
use neue_core::ai::chat::{MODE_CHAT, MODE_TUNE};
use neue_core::ai::trace::run_trace;

/// Where there is no line.
pub(super) const NONE: &str = "Nothing that is recorded shows a loss that is more than chance.";

pub(super) fn group(group: Group) -> &'static str {
    match group {
        Group::Outcome => "What the work came to",
        Group::Effort => "What it took",
    }
}

/// What was lost. Who said a No or took a write out is not told apart in every record, so it is not here either.
fn kind(kind: Kind) -> &'static str {
    match kind {
        Kind::GameLost => "Games lost",
        Kind::AnsweredNo => "Answered No by you or Claude",
        Kind::Undone => "Undone by you or Claude",
        Kind::FoundWrong => "Found wrong once it was said",
        Kind::RuleAgain => "The same rule broken again",
        Kind::NotWritten => "Writes that did not go in",
        Kind::NoGoal => "Work that came to nothing",
        Kind::RunFailed => "Runs that failed or ran out of steps",
    }
}

fn about(about: &About, named: &dyn Fn(&str) -> Option<String>, assistant: &str) -> Option<String> {
    let deck = |id: &str| named(id).unwrap_or_else(|| "a deck that is gone".to_string());
    Some(match about {
        About::All => return None,
        About::Tool(name) if name == "deck_propose" => "changes proposed to a deck".to_string(),
        About::Tool(name) => name.replace('_', " "),
        About::Work(mode) if mode == MODE_CHAT => "a conversation".to_string(),
        About::Work(mode) if mode == MODE_TUNE => "Fine Tuning".to_string(),
        About::Work(mode) => ai_modes::of(mode).heading.map_or_else(|| mode.replace('-', " "), String::from),
        About::Role(role) => format!("the {role}"),
        About::Rule(rule) => rule.clone(),
        About::Resource(what) => format!("a crew's write to the {what}"),
        About::Drafts => "Heavy Swarm's drafts".to_string(),
        About::Answers => format!("{assistant}'s answers"),
        About::Marked => "what you marked".to_string(),
        About::Deck(own, None) => deck(own),
        About::Deck(own, Some(other)) => format!("{} against {}", deck(own), deck(other)),
        About::AiSeat => format!("{assistant} at the table against you"),
    })
}

pub(super) fn title(line: &Weak, named: &dyn Fn(&str) -> Option<String>, assistant: &str) -> String {
    let what = kind(line.kind);
    about(&line.about, named, assistant).map_or_else(|| what.to_string(), |about| format!("{what}: {about}"))
}

pub(super) fn count(line: &Weak) -> String {
    format!("{} of {} in {} days", line.lost, line.of, line.kind.days())
}

/// The first `most` of a line's files, and how many more there are.
pub(super) fn files(files: &[String], most: usize) -> String {
    let named = files.iter().take(most).map(String::as_str).collect::<Vec<_>>().join(", ");
    match files.len().saturating_sub(most) {
        0 => format!("From {named}"),
        1 => format!("From {named} and 1 more file"),
        n => format!("From {named} and {n} more files"),
    }
}

/// This week's and the one's before, which are no loss: what stands proven moves for other reasons too.
pub(super) fn cost([week, before]: [Cost; 2]) -> [String; 2] {
    let one = |when: &str, cost: Cost| {
        let each = i64::try_from(cost.proven).ok().and_then(|n| cost.tokens.checked_div(n));
        let each = each.map_or_else(String::new, |each| format!(", {} for each", run_trace::tokens(each)));
        format!(
            "{when}: {} tokens, {} things proven that stand now{each}.",
            run_trace::tokens(cost.tokens),
            cost.proven
        )
    };
    [one("The last 7 days", week), one("The 7 before", before)]
}

/// What the app does not record yet, and what is read in its place.
pub(super) fn absent(absent: &[Absent]) -> Vec<String> {
    let one = |of: &Absent| match of {
        Absent::Rules => "A rule for every mistake is not kept yet. Heavy Swarm's own checks are counted meanwhile.",
        Absent::Questions => {
            "Questions put to you are not kept yet. A tool you refused and a proposal you turned down are counted meanwhile."
        }
        Absent::Goals => "Goals are not kept yet. Agents' tasks that came to nothing are counted meanwhile.",
    };
    absent.iter().map(|of| one(of).to_string()).collect()
}

/// The files that do not read, at most this many by name.
const UNREAD: usize = 5;

pub(super) fn unread(unread: &[String]) -> Option<String> {
    (!unread.is_empty()).then(|| {
        let from = files(unread, UNREAD);
        format!("Not read, or not whole, so some of it is not counted: {}.", from.trim_start_matches("From "))
    })
}
