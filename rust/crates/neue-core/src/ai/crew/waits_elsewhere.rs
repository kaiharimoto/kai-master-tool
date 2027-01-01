//! What a crew wrote on another of the person's devices and waits there for their Keep, as the questions tell of it: the place it went to travels
//! between the devices, and the review in which it waits does not. It only ever adds to what this device knows by itself
//! (`Reviews::launder`). No Kotlin has it. Its tests: `neue-core/tests/waits_elsewhere.rs`.

use crate::ai::memory::ai_memory;
use crate::ai::playbook::playbook::{self, Confidence, Play};
use crate::ai::questions::tray::{Question, State, Tray};
use crate::ai::{take, tool_spec};
use crate::json::{self, Element};
use crate::kotlinx::{self, Config};
use crate::sync::sha256;

use super::crew_review::{self, CrewWrite, EntryChange, FILE, MEMORY, PENDING};
use super::proven_alone::KIND;
use super::review_targets;

/// Said where a question names nothing that was read.
const ELSEWHERE: &str = "something read on another device";

/// A tool of each kind of place that is reviewed, for the files that a resource may mean.
const TOOLS: [&str; 6] = ["memory", "playbook_write", "reader_guide", "session_report", "skill_manage", "code_propose"];

/// A write that waits on another device, as a question tells of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    /// The conversation it is of.
    pub of: String,
    /// It, with a memory's entries and nothing else of what it wrote.
    pub write: CrewWrite,
    /// What [`prints`] made of it; empty where the question was asked before there were any.
    prints: Vec<String>,
}

/// A print of each thing that `w` put in its place, for a question to travel with: a playbook's entry, a chapter or a part of a guide's front, or
/// a whole file. None of a memory's, whose entries the question has whole, nor of what was taken out.
#[must_use]
pub fn prints(w: &CrewWrite) -> Vec<String> {
    match w.kind.as_str() {
        MEMORY => Vec::new(),
        FILE => w.after.iter().map(|text| print(&w.path, text)).collect(),
        _ => w.entries.iter().filter_map(print_of).collect(),
    }
}

fn print_of(c: &EntryChange) -> Option<String> {
    let moved = [crew_review::ORDER, crew_review::WHOLE].contains(&c.id.as_str());
    c.after.as_ref().filter(|_| !moved).map(|after| print(&c.id, after))
}

/// What a check of the app's own sets, and when, is no other entry.
fn print(id: &str, says: &str) -> String {
    const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };
    let play = kotlinx::decode::<Play>(says, &JSON).ok();
    let bare = play.map(|p| Play { check: None, confidence: Confidence::Stated, updated_at: 0, ..p });
    let said = bare.and_then(|p| kotlinx::encode(&p, &JSON).ok()).unwrap_or_else(|| says.to_string());
    take(&sha256::hex_text(&format!("{id}\n{said}")), 24)
}

/// The writes that the questions of `tray` say wait.
#[must_use]
pub fn told(tray: &Tray) -> Vec<Told> {
    // A no whose change stands still has not been carried out yet, and its words are nobody's until it is.
    let waits = |q: &&Question| matches!(tray.state(q), State::Open | State::No);
    tray.all().filter(waits).filter_map(one).collect()
}

fn one(q: &Question) -> Option<Told> {
    let deed = q.does.as_ref().filter(|deed| deed.kind == KIND)?;
    let (of, n) = deed.of.rsplit_once('/')?;
    let Element::Object(change) = json::parse_strict(&deed.data).ok()? else { return None };
    let resource = tool_spec::string(&change, "resource")?;
    let outside = if q.outside.is_empty() { vec![ELSEWHERE.to_string()] } else { q.outside.clone() };
    let write = CrewWrite {
        n: n.parse().ok()?,
        task: q.by.task.clone(),
        role: String::new(),
        tool: String::new(),
        resource: resource.to_string(),
        words: String::new(),
        at: q.at,
        path: String::new(),
        kind: FILE.to_string(),
        added: tool_spec::strings(&change, "added"),
        removed: Vec::new(),
        entries: Vec::new(),
        before: None,
        after: None,
        state: PENDING.to_string(),
        why: String::new(),
        outside,
    };
    Some(Told { of: of.to_string(), write, prints: tool_spec::strings(&change, "prints") })
}

/// What of `told` stands in its place still, as `read` gives the files of Ai's folder; none where nothing does: what the person has changed since is
/// theirs. A question that names nothing of what was written is read as the whole place.
#[must_use]
pub fn standing(told: &Told, read: &dyn Fn(&str) -> Option<String>) -> Option<CrewWrite> {
    let own = &told.write;
    let places = TOOLS.iter().filter_map(|tool| review_targets::target(tool, &own.resource));
    let mut there = places.filter_map(|(path, kind)| Some((read(&path)?, path, kind)));
    there.find_map(|(text, path, kind)| {
        let base = CrewWrite { path, kind: kind.to_string(), added: Vec::new(), ..own.clone() };
        if kind == MEMORY && !own.added.is_empty() {
            let entries = ai_memory::parse(&text).entries;
            let added: Vec<String> = own.added.iter().filter(|e| entries.contains(e)).cloned().collect();
            return (!added.is_empty()).then_some(CrewWrite { added, ..base });
        }
        if told.prints.is_empty() {
            return Some(CrewWrite { kind: FILE.to_string(), ..base });
        }
        // All that stands there, as a write of the whole of it would have it.
        let whole = match kind {
            crew_review::PLAYBOOK => {
                let deck = own.resource.split_once(':').map_or("", |(_, deck)| deck);
                crew_review::playbook(&base, None, playbook::read(Some(&text), deck).as_ref()).ok()?
            }
            crew_review::BOOK => crew_review::book(&base, None, Some(&text)).ok()?,
            _ => crew_review::file(&base, None, Some(&text)),
        }?;
        if whole.kind == FILE {
            return prints(&whole).iter().any(|p| told.prints.contains(p)).then_some(base);
        }
        let its = |c: &EntryChange| print_of(c).is_some_and(|p| told.prints.contains(&p));
        let entries: Vec<EntryChange> = whole.entries.iter().filter(|c| its(c)).cloned().collect();
        (!entries.is_empty()).then_some(CrewWrite { entries, ..base })
    })
}
