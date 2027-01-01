//! What Heavy Swarm wrote and its advisor held over for the person, asked in the tray beside the rest. Each is read from its campaign's own journal and
//! drafts on this device (`ai::swarm::campaigns`), and never from a tray's file, which a sync brings: so no file from elsewhere asks one.
//!
//! **A yes is a Keep and a no an Undo, by the journal's own way** (`Campaigns::answer`): the app's gates run again first, and the person's word
//! lifts none. They may take a while, so the next question comes meanwhile, and what came of it is said once it is known. What could not be
//! carried out is asked again, and says why.

use neue_core::ai::crew::crew_review::{self, CrewWrite, EntryChange};
use neue_core::ai::questions::reading;
use neue_core::ai::swarm::keep::chapter;
use neue_core::ai::swarm::keep::draft::{Draft, DraftOp};
use neue_core::ai::swarm::keep::keep_journal::JournalEntry;
use neue_kit::kit::Kit;
use neue_kit::layout::Node;

use super::{dialog, writes};
use crate::ai::crews;
use crate::ai::swarm::campaigns::{self, Campaigns};
use crate::shell::{App, Held, Note};
use crate::work::{Came, Work};

/// What begins the name of one, where a question of a tray has its id: none of those begins so.
pub(super) const DRAFT: &str = "#";

/// A draft that is held over for the person, as it was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HeldDraft {
    /// The journal's entry that holds it, and its campaign: what an answer is to.
    pub key: String,
    /// The campaign, and the draft by its own id: what the morning report knows it by.
    of: (String, String),
    /// When it was held.
    pub at: i64,
    /// The deck it is for.
    pub deck: String,
    /// What the journal calls it, quoted.
    title: String,
    /// Who held it, as the journal says it, and why.
    by: String,
    reasons: Vec<String>,
    /// What its task read from outside the app.
    outside: Vec<String>,
    /// Where it would go.
    place: &'static str,
    /// Whether it was in already and could not be taken out.
    inside: bool,
    /// All of it, as it is read out.
    change: String,
}

impl HeldDraft {
    /// `d`, which the entry `e` of `campaign`'s journal holds.
    pub(crate) fn of(campaign: &str, d: &Draft, e: &JournalEntry) -> Self {
        let change =
            |op: &DraftOp| EntryChange { id: op.id.clone(), before: op.before.clone(), after: Some(op.after.clone()) };
        let kind = if chapter::is(d) { crew_review::BOOK } else { crew_review::PLAYBOOK };
        // As the tray reads out what any swarm wrote.
        let write = CrewWrite {
            n: e.n,
            task: d.task.clone(),
            role: d.role.clone(),
            tool: String::new(),
            resource: d.resource.clone(),
            words: String::new(),
            at: e.at,
            path: String::new(),
            kind: kind.to_string(),
            added: Vec::new(),
            removed: Vec::new(),
            entries: d.ops.iter().map(change).collect(),
            before: None,
            after: None,
            state: crew_review::PENDING.to_string(),
            why: String::new(),
            outside: d.outside.clone(),
        };
        Self {
            key: format!("{DRAFT}{}:{campaign}", e.n),
            of: (campaign.to_string(), d.id.clone()),
            at: e.at,
            deck: d.deck.clone(),
            title: reading::quote(&e.title, 160),
            by: e.by.words(),
            reasons: e.reasons.iter().take(4).map(|why| reading::quote(why, 600)).collect(),
            outside: d.outside.clone(),
            place: if chapter::is(d) { "the guide" } else { "the playbook" },
            inside: !e.undo.is_empty(),
            change: writes::reads(&write).text().to_string(),
        }
    }

    /// It as a line names it.
    pub(super) fn called(&self) -> &str {
        &self.title
    }

    /// What the person reads before they answer, `said` being why an earlier yes of theirs was not carried out.
    pub(super) fn shown(&self, kit: &Kit, said: Option<&str>) -> Vec<Node> {
        let words = |words: &str| kit.words(words, false, false);
        let mut parts =
            vec![kit.words(&format!("A draft of Heavy Swarm\u{2019}s is right: {}", self.title), true, false)];
        parts.extend(said.map(|why| words(&format!("Your last answer was not carried out. {why}"))));
        let (from, rest) = dialog::read_from(kit, "Written", self.outside.iter().map(String::as_str).collect());
        parts.extend(from);
        // The journal writes a stroke where nobody is named.
        let by = Some(&self.by).filter(|by| by.chars().any(char::is_alphanumeric));
        let mut why: Vec<Node> = by.map(|by| words(&format!("Held by {by}."))).into_iter().collect();
        why.extend(self.reasons.iter().map(|reason| words(reason)));
        parts.push(dialog::part(kit, "Why it is left to you", why));
        let place = self.place;
        let does = if self.inside {
            format!("It is in {place} still, for it could not be taken out again. No tries that once more.")
        } else {
            format!("Yes puts it into {place}, if it still passes the app\u{2019}s own checks. No leaves it out.")
        };
        parts.push(dialog::part(kit, "What your answer does", vec![words(&does)]));
        parts.push(dialog::part(kit, "The change itself", vec![words(&self.change)]));
        parts.extend(rest);
        parts
    }
}

/// An answer that is being carried out.
struct Under {
    draft: HeldDraft,
    yes: bool,
    work: Work<Result<String, String>>,
}

/// What the person has answered of them since the app was opened.
#[derive(Default)]
pub(crate) struct Answers {
    under: Vec<Under>,
    /// Those that are done with.
    done: Vec<String>,
    /// Why one is asked again.
    failed: Vec<(String, String)>,
}

impl Held for Answers {
    fn make(_: &App) -> Self {
        Self::default()
    }
}

/// Those that wait for the person's answer, the oldest first.
pub(crate) fn asked(app: &App) -> Vec<&HeldDraft> {
    let ai = &app.settings().ai;
    if app.android || !ai.enabled || !ai.heavy_swarm {
        return Vec::new();
    }
    let answers = app.held::<Answers>();
    let waits = |d: &&HeldDraft| {
        answers.is_none_or(|a| !a.done.contains(&d.key) && a.under.iter().all(|under| under.draft.key != d.key))
    };
    app.held::<Campaigns>().map(|all| all.held.iter().filter(waits).collect()).unwrap_or_default()
}

/// Whether the draft `id` of `campaign` is asked about here.
pub(crate) fn asks(app: &App, campaign: &str, id: &str) -> bool {
    asked(app).iter().any(|d| (d.of.0.as_str(), d.of.1.as_str()) == (campaign, id))
}

/// Why the last answer to `key` was not carried out.
pub(super) fn failed<'a>(app: &'a App, key: &str) -> Option<&'a str> {
    app.held::<Answers>()?.failed.iter().find(|(of, _)| of == key).map(|(_, why)| why.as_str())
}

/// **The person's yes or no** to `key`, with their reason.
///
/// # Errors
///
/// It is not asked any more, or nothing runs Heavy Swarm here.
pub(super) fn answer(app: &mut App, key: &str, yes: bool, why: &str) -> Result<(), String> {
    let draft =
        asked(app).into_iter().find(|d| d.key == key).cloned().ok_or("It needs no answer from you any more.")?;
    let swarm = crews::swarm(app).ok_or("Heavy Swarm does not run here.")?;
    let of = key.strip_prefix(DRAFT).and_then(|of| of.split_once(':'));
    let (n, campaign) = of.and_then(|(n, of)| Some((n.parse().ok()?, of.to_string()))).ok_or("It has no such name.")?;
    let why = why.to_string();
    let work = Work::begin("tray-draft", app.waker.clone(), move |_, tell| {
        tell.say(swarm.answer(&campaign, n, yes, &why));
    })?;
    app.with(|answers: &mut Answers, _| {
        answers.failed.retain(|(of, _)| of != key);
        answers.under.push(Under { draft, yes, work });
    });
    Ok(())
}

/// What came of the answers since the last tick, each said in a note. Whether there is any.
pub(crate) fn hear(app: &mut App) -> bool {
    if app.held::<Answers>().is_none_or(|answers| answers.under.is_empty()) {
        return false;
    }
    let came = app.with(|answers: &mut Answers, _| {
        let mut came = Vec::new();
        answers.under.retain_mut(|under| {
            let said = match under.work.next() {
                None => return true,
                Some(Came::Found(said)) => said,
                Some(Came::Died(why)) => Err(why),
                Some(Came::Over) => Err("It ended before it was done.".to_string()),
            };
            came.push((under.draft.clone(), under.yes, said));
            false
        });
        for (draft, _, said) in &came {
            match said {
                Ok(_) => answers.done.push(draft.key.clone()),
                Err(why) => answers.failed.push((draft.key.clone(), why.clone())),
            }
        }
        came
    });
    for (draft, yes, said) in &came {
        let words = match said {
            Ok(words) if words == "Kept." => format!("{} is in {} now.", draft.title, draft.place),
            // The no was said where it was given, and there is no more to it.
            Ok(words) if !yes && words == "Undone." => continue,
            Ok(words) => format!("{}: {words}", draft.title),
            Err(why) => format!("{} is asked again. {why}", draft.title),
        };
        dialog::notes(app, Note::new(words));
    }
    if !came.is_empty() {
        campaigns::reread(app);
    }
    !came.is_empty()
}
