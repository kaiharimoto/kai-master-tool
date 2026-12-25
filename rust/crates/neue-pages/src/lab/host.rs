//! What answers a lab run's tools (`LabHost.kt`): never the panel's host, whose policy reads the panel's conversation, its face and
//! its crews. Deny by default: the run's own book, notes, plan and skills on its own copies, the app's reads by the app's own
//! handlers as a shipped run is answered, and nothing else. It holds no handle that writes outside the run's folder.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use neue_core::ai::agent_loop::{Thrown, ToolRunner};
use neue_core::ai::chat::{ChatTurn, ToolResult, ToolUse};
use neue_core::ai::evidence::numbers;
use neue_core::ai::lab::lab_book::{self, Beside};
use neue_core::ai::lab::lab_snapshot::{LabSnapshot, SkillCopy};
use neue_core::ai::lab::lab_tools::{LAB_OWN, NOT_HERE, PASS_THROUGH};
use neue_core::ai::lab::lab_trial::Call;
use neue_core::ai::memory::ai_memory::{self, MemoryDoc, MemoryKind, MemoryWrite};
use neue_core::ai::memory::memory_query;
use neue_core::ai::report::book::book_writer::Context;
use neue_core::ai::report::book::guide_book::GuideBook;
use neue_core::ai::report::reader_guide;
use neue_core::ai::skills::skills;
use neue_core::ai::tool_spec::{int, string, strings};
use neue_core::json::{Element, Object};
use neue_core::kotlin;

use super::bench::Bench;
use crate::study::halt::Halt;
use crate::tools::numbers::PLAN_MAX;
use crate::tools::{Answer, Caller, Calls, Ends, Runner, Study};

/// `DECK_READS`: reads that show the builder's deck when none is named: here they read the trial's.
const DECK_READS: [&str; 3] = ["get_deck", "hand_odds", "get_siding"];

/// What a run holds of its own.
pub(super) struct Own {
    pub book: GuideBook,
    pub notes: String,
    /// `calls`: what each call was, by its id.
    pub calls: Vec<(String, Call)>,
    /// The run's turns.
    pub turns: Vec<ChatTurn>,
}

/// `LabHost`.
pub(super) struct LabHost<'a> {
    pub bench: &'a Bench,
    pub snap: &'a LabSnapshot,
    pub skills: &'a [SkillCopy],
    pub partial: bool,
    /// Numbers the app put in the first message: they prove, as the app worked them out.
    pub facts: Vec<String>,
    pub own: Rc<RefCell<Own>>,
    /// Writes the run's book and notes to its folder.
    pub save: &'a dyn Fn(&GuideBook, &str) -> Result<(), String>,
    pub calls: Calls,
    pub halt: Halt,
}

impl ToolRunner for LabHost<'_> {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        let name = call.name.strip_prefix("mcp__neue__").unwrap_or(&call.name);
        let begun = self.bench.now();
        let mut refused = "";
        let answer = match name {
            "reader_guide" => self.reader_guide(&call.input).map(|(answer, why)| {
                refused = why.unwrap_or_default();
                answer
            }),
            "memory_read" => Ok(self.memory_read(&call.input)),
            "memory" => self.memory(&call.input),
            "skill_view" => Ok(self.skill_view(string(&call.input, "name").unwrap_or_default())),
            "todo_write" => Ok(todo(&strings(&call.input, "items"))),
            _ if PASS_THROUGH.contains(&name) => self.pass_through(name, call)?,
            _ => Ok(Answer { summary: "Not available".into(), ..Answer::fail(NOT_HERE) }),
        };
        debug_assert!(LAB_OWN.contains(&"todo_write"));
        let answer = answer.unwrap_or_else(|why| Answer {
            summary: "Failed".into(),
            ..Answer::fail(format!("The app failed running {name}: {why}"))
        });
        let action = if name == "reader_guide" { string(&call.input, "action").unwrap_or_default() } else { "" };
        let made = Call {
            name: name.to_string(),
            action: action.to_string(),
            error: answer.is_error,
            not_here: answer.is_error && answer.content == NOT_HERE,
            refused: refused.to_string(),
            ms: self.bench.now() - begun,
            chars: i32::try_from(kotlin::length(&answer.content)).unwrap_or(i32::MAX),
        };
        let mut own = self.own.borrow_mut();
        match own.calls.iter_mut().find(|(id, _)| *id == call.id) {
            Some((_, had)) => *had = made,
            None => own.calls.push((call.id.clone(), made)),
        }
        let mut result = ToolResult::new(&call.id, &call.name, &answer.content);
        (result.is_error, result.summary) = (answer.is_error, answer.summary);
        Ok(result)
    }
}

/// `AiMemoryTools`' plan, the run's own: never the panel's.
fn todo(items: &[String]) -> Answer {
    let plan: Vec<&str> = items.iter().map(|s| kotlin::trim(s)).filter(|s| !s.is_empty()).take(PLAN_MAX).collect();
    let done = plan.iter().filter(|s| s.get(..3).is_some_and(|m| m.eq_ignore_ascii_case("[x]"))).count();
    let of = plan.len();
    Answer::ok(format!("Plan shown: {done} of {of} done."), format!("Plan: {done} of {of} done"))
}

fn not_available(words: &str) -> Answer {
    Answer { summary: "Not available".into(), ..Answer::fail(words) }
}

impl LabHost<'_> {
    /// With a chapter's context as the shipped tool makes it.
    fn with<R>(&self, notes: &str, does: impl FnOnce(&Context<'_>) -> R) -> R {
        let hash = reader_guide::hash_of(notes);
        self.bench.context((&self.snap.main, &self.snap.extra), &self.snap.deck_print, &hash, self.bench.now(), does)
    }

    fn reader_guide(&mut self, i: &Object) -> Result<(Answer, Option<&'static str>), String> {
        let mut own = self.own.borrow_mut();
        let entries = ai_memory::parse(&own.notes).entries;
        let beside = Beside { transcript: &own.turns, notes: &entries, app_facts: &self.facts };
        let out = self.with(&own.notes, |ctx| lab_book::run(i, &own.book, ctx, beside, self.partial));
        let out = out.map_err(|why| why.what)?;
        if out.result.ok && out.result.book != own.book {
            own.book = GuideBook { notes_hash: reader_guide::hash_of(&own.notes), ..out.result.book };
            (self.save)(&own.book, &own.notes)?;
        }
        let summary = format!("reader_guide {}", string(i, "action").unwrap_or_default());
        // A partial chapter is kept and says what is left: an answer, though the record counts its refusal.
        Ok((Answer { is_error: !out.result.ok, ..Answer::ok(out.result.message, summary) }, out.refused))
    }

    fn doc(&self) -> MemoryDoc {
        let own = self.own.borrow();
        if kotlin::is_blank(&own.notes) {
            MemoryDoc::blank(&ai_memory::title(MemoryKind::Guide, &self.snap.deck_name))
        } else {
            ai_memory::parse(&own.notes)
        }
    }

    fn memory_read(&self, i: &Object) -> Answer {
        if string(i, "scope") != Some("guide") {
            return not_available("Only the deck's guide (scope guide) is read in this conversation.");
        }
        let doc = self.doc();
        let titled = doc.preamble.iter().find_map(|l| l.strip_prefix("# ")).map(|t| kotlin::trim(t).to_string());
        let title = titled.unwrap_or_else(|| ai_memory::title(MemoryKind::Guide, &self.snap.deck_name));
        let (query, label) = (string(i, "query"), string(i, "label"));
        let said = memory_query::read(&doc, &title, query, label, int(i, "from"), int(i, "count"), memory_query::PAGE);
        Answer::ok(said, "Read guide memory")
    }

    /// The guide's notes, the run's copy: a number held to what the run worked out, as the shipped tool holds it.
    fn memory(&mut self, i: &Object) -> Result<Answer, String> {
        if string(i, "scope") != Some("guide") {
            return Ok(not_available("This conversation writes to the deck's guide only (scope guide)."));
        }
        let (text, old) = (string(i, "text"), string(i, "old_text"));
        let doc = self.doc();
        let kind = MemoryKind::Guide;
        let write = match string(i, "action") {
            Some("add") => match text {
                Some(text) => ai_memory::add(&doc, text, kind.limit(), kind.entry_limit()),
                None => return Ok(Answer::fail("add needs text.")),
            },
            Some("replace") => match (old, text) {
                (Some(old), Some(text)) => ai_memory::replace(&doc, old, text, kind.limit(), kind.entry_limit()),
                (None, _) => return Ok(Answer::fail("replace needs old_text.")),
                (_, None) => return Ok(Answer::fail("replace needs text.")),
            },
            Some("remove") => match old.or(text) {
                Some(old) => ai_memory::remove(&doc, old),
                None => return Ok(Answer::fail("remove needs old_text.")),
            },
            _ => return Ok(Answer::fail("Actions: add, replace, remove.")),
        };
        let (doc_now, message) = match write {
            MemoryWrite::Refused(why) => return Ok(Answer::fail(why)),
            MemoryWrite::Done(doc, message) => (doc, message),
        };
        let mut own = self.own.borrow_mut();
        if let Some(text) = text.filter(|t| !numbers::is_estimate(t)) {
            let beside = Beside { transcript: &own.turns, notes: &doc.entries, app_facts: &self.facts };
            let p = self.with(&own.notes, |ctx| lab_book::proofs(&own.book, ctx, beside));
            let missing = numbers::unsourced(text, &p.sources, &p.calculated);
            if !missing.is_empty() {
                let said: Vec<String> = missing.iter().map(|m| format!("\u{201c}{}\u{201d}", m.written)).collect();
                return Ok(Answer::fail(format!(
                    "Not written: a number nothing computed \u{2014} {}. Compute it first, or mark it \u{201c}(estimate)\u{201d}.",
                    said.join(", ")
                )));
            }
        }
        own.notes = doc_now.render();
        (self.save)(&own.book, &own.notes)?;
        Ok(Answer::ok(message, "Remembered in the guide"))
    }

    fn skill_view(&self, name: &str) -> Answer {
        let slug = skills::slug(name);
        if let Some(skill) = self.skills.iter().find(|s| s.name == slug) {
            return Answer::ok(&*skill.body, format!("Read the skill {}", skill.name));
        }
        let all: Vec<&str> = self.skills.iter().map(|s| s.name.as_str()).collect();
        Answer::fail(format!("No skill {name}. Skills: {}.", all.join(", ")))
    }

    /// A read of the app, by the handler that answers it in a shipped run; a deck left unnamed is the trial's.
    fn pass_through(&mut self, name: &str, call: &ToolUse) -> Result<Result<Answer, String>, Thrown> {
        let mut input = call.input.clone();
        if DECK_READS.contains(&name) && string(&input, "deck_id").is_none_or(kotlin::is_blank) {
            input.put("deck_id", Element::string(self.snap.deck_id.clone()));
        }
        let (own, snap) = (self.own.borrow().turns.clone(), self.snap);
        let study =
            Study { deck: snap.deck_id.clone(), deck_name: snap.deck_name.clone(), turns: own, ..Study::default() };
        let caller = move || Caller { study: Some(study.clone()), lab: true, ..Caller::default() };
        let halt = self.halt.clone();
        let until = Box::new(move |ends: Ends| Box::new(halt.also(ends)) as Box<dyn std::any::Any>);
        let mut runner = Runner { calls: self.calls.clone(), caller: Arc::new(caller), until };
        let asked = ToolUse { name: name.to_string(), input, ..call.clone() };
        let result = runner.run(&asked)?;
        Ok(Ok(Answer { is_error: result.is_error, ..Answer::ok(result.content, result.summary) }))
    }
}
