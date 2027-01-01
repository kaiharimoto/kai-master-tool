//! Memory, skills, past conversations and the report (`AiMemoryTools`), and how full the conversation is (`AiContext`,
//! `AiMemoryRoom`). A course study keeps to its own deck's guide; an agent writes where its claim was judged.

use neue_core::ai::asked::{Asked, Said};
use neue_core::ai::better::skill_versions::{self, Change};
use neue_core::ai::brain::brain_checks;
use neue_core::ai::chat::{self, AiSession, ChatTurn, MODE_AGENT, Part, Role, SESSION_JSON};
use neue_core::ai::check::disputed;
use neue_core::ai::code::{code_package, code_tools};
use neue_core::ai::context_windows;
use neue_core::ai::crew::claim_scope;
use neue_core::ai::evidence::evidence::{self, Source, Verdict};
use neue_core::ai::evidence::ledger::{self, Proven};
use neue_core::ai::exam::author_exam;
use neue_core::ai::lint::claim;
use neue_core::ai::memory::ai_memory::{self, MemoryDoc, MemoryKind, MemoryWrite};
use neue_core::ai::memory::quoted::Passage;
use neue_core::ai::memory::{guide_work, memory_budget, memory_query, memory_review};
use neue_core::ai::providers::providers::{self, ConnectKind, Wire};
use neue_core::ai::report::{report_measures, session_report};
use neue_core::ai::skills::built_in_skills;
use neue_core::ai::skills::skills::{self, Skill};
use neue_core::ai::tool_spec::{self, ToolSpec};
use neue_core::ai::vision::read_cards;
use neue_core::ai::web::one_line;
use neue_core::duel::coach::review;
use neue_core::duel::record::duel_results;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::kotlinx;
use neue_core::stored::generated::AiConnection;
use neue_core::stored::generated::DeckWeb;

use super::decks::{DECK_IS_GONE, is_gone, print, stored};
use super::{Answer, Desk, Group, PHASE, Quoted, ReadBack, Reply, files, policy, units, wrote};
use crate::ai::skill_files;
use crate::library::{day, fixed, now};
use crate::lint;
use crate::prep;
use crate::shell::App;
use crate::webs::Webs;

/// The tools of Ai's memory.
pub(crate) struct Memory;

type Told = Result<Answer, String>;

impl Group for Memory {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        let string = |key: &str| tool_spec::string(i, key);
        let int = |key: &str| tool_spec::int(i, key);
        // Every field a tool must have was asked for before it came here (`ToolArgs.problem`).
        let must = |key: &str| super::must(i, key);
        let said: Told = match name {
            "memory" => must("action").and_then(|action| {
                let scope = must("scope")?;
                memory(desk, action, scope, i)
            }),
            "memory_read" => must("scope").map(|scope| memory_read(desk, scope, i)),
            "skill_view" => must("name").map(|name| skill_view(desk.app, name)),
            "skill_manage" => return Some(skill_manage(desk, i)),
            "session_search" => {
                must("query").and_then(|query| session_search(desk.app, query, int("limit").unwrap_or(12)))
            }
            "session_report" => session_report(desk, i),
            "resolve_cards" => Ok(resolve_cards(desk.app, &tool_spec::objects(i, "cards"))),
            "recall" => {
                let scope = string("scope").unwrap_or("this");
                Ok(recall(desk, string("query").unwrap_or_default(), scope, int("limit").unwrap_or(8)))
            }
            "context_status" => Ok(Answer::ok(context_report(desk), "Checked how full its memory is")),
            "compact" => {
                if let Some(why) = compact_refusal(desk) {
                    return Some(Answer::fail(why).into());
                }
                desk.talk.compact = Some(string("focus").map(String::from));
                Ok(Answer::ok(
                    "The start of this conversation will be summarised as soon as this answer is done.",
                    "Asked to summarise the start of the conversation",
                ))
            }
            _ => return None,
        };
        Some(said.into())
    }
}

// ---- which file ----------------------------------------------------------------------------------------------------

/// The deck a guide, report or book write is about: a Fine Tuning run's own to its end, whatever the builder shows meanwhile;
/// else the builder's.
pub(super) fn about(desk: &Desk<'_>) -> (Option<String>, String) {
    if let Some((deck, name)) = &desk.caller.about {
        return (Some(deck.clone()), name.clone());
    }
    let pinned = desk.talk.session.as_ref().filter(|s| s.pins_guide());
    let builder = &desk.app.builder;
    (
        pinned.and_then(|s| s.deck_id.clone()).or_else(|| builder.deck_id.clone()),
        pinned.and_then(|s| s.deck_name.as_deref().map(one_line::joined)).unwrap_or_else(|| builder.named()),
    )
}

/// A memory file: its kind, whose it is, and its name.
type Target = (MemoryKind, Option<String>, String);

fn web_named(app: &mut App, id: &str) -> Option<String> {
    app.with(|webs: &mut Webs, _| webs.library().by_id(Some(id)).map(DeckWeb::named))
}

fn target(desk: &mut Desk<'_>, scope: &str, id: Option<&str>) -> Option<Target> {
    match scope {
        "user" => Some((MemoryKind::User, None, desk.name())),
        "agent" => Some((MemoryKind::Agent, None, desk.name())),
        // How the deck plays: a course study writes the guide of the deck it was started for, whatever the builder shows.
        "guide" => {
            if let Some(study) = &desk.caller.study {
                return Some((MemoryKind::Guide, Some(study.deck.clone()), one_line::joined(&study.deck_name)));
            }
            let (about, name) = about(desk);
            let of = id.map(String::from).or_else(|| about.clone())?;
            let name = if Some(&of) == about.as_ref() { name } else { "this deck".into() };
            Some((MemoryKind::Guide, Some(of), name))
        }
        "web" => {
            let app = &mut *desk.app;
            if let Some(id) = id
                && let Some(name) = web_named(app, id)
            {
                return Some((MemoryKind::Web, Some(id.into()), name));
            }
            let here = policy::scope_on(app, desk.caller.about.as_ref()).filter(|s| s.kind == MemoryKind::Web)?;
            let name = web_named(app, &here.id)?;
            Some((MemoryKind::Web, Some(here.id), name))
        }
        "deck" => {
            if let Some(id) = id {
                return Some((MemoryKind::Deck, Some(id.into()), desk.app.builder.named()));
            }
            // A deck in a web keeps its notes in the web's file.
            let here = policy::scope_on(desk.app, desk.caller.about.as_ref())?;
            let kind = if here.kind == MemoryKind::Web { MemoryKind::Web } else { MemoryKind::Deck };
            Some((kind, Some(here.id), here.name))
        }
        _ => None,
    }
}

/// `targetNow`: [`target`] of a conversation read back once it is over ([`ReadBack`]): the deck and web it was about at its last
/// message, never what is open by now, and none where that is not known or gone since. A deck put in a web since has its notes
/// there.
fn target_now(desk: &mut Desk<'_>, scope: &str, id: Option<&str>) -> Option<Target> {
    let Some(ReadBack { about: stood, .. }) = desk.caller.read_back.clone() else { return target(desk, scope, id) };
    if id.is_some() || matches!(scope, "user" | "agent") {
        return target(desk, scope, id);
    }
    let stood = stood?;
    let is_kept = |app: &App, deck: &str| stored(app, deck).is_ok_and(|deck| deck.is_some());
    if scope == "guide" {
        let id = stood.deck.filter(|id| is_kept(desk.app, id))?;
        return Some((MemoryKind::Guide, Some(id), stood.deck_name));
    }
    let at = stood.scope?;
    let web = desk.app.with(|webs: &mut Webs, _| {
        let (webs, id) = (webs.library(), Some(at.id.as_str()));
        let web = if at.kind == MemoryKind::Web { webs.by_id(id) } else { webs.web_of(id) };
        web.map(|web| (web.id.clone(), web.named()))
    });
    match web {
        Some((id, name)) => Some((MemoryKind::Web, Some(id), name)),
        None if at.kind == MemoryKind::Deck && scope == "deck" && is_kept(desk.app, &at.id) => {
            Some((MemoryKind::Deck, Some(at.id), at.name))
        }
        None => None,
    }
}

/// Why there is no file for `scope`.
fn nowhere(desk: &Desk<'_>, scope: &str) -> &'static str {
    if desk.caller.read_back.is_some() {
        "The deck or web that conversation was about is not known, or gone: only the scopes user and agent are written to now."
    } else if scope == "web" {
        "No web is in scope: the open deck is in no web, and none is on screen."
    } else {
        "Save the deck first; a deck never saved has no notes or guide yet."
    }
}

/// The file an agent's claim was judged on, "guide:<deck>"; none where it names nothing that is written to.
fn pinned_target(app: &mut App, on: &str) -> Option<Target> {
    let (kind, id) = on.split_once(':').unwrap_or((on, ""));
    if kotlin::is_blank(id) {
        return None;
    }
    let builder = &app.builder;
    let deck = if builder.deck_id.as_deref() == Some(id) { builder.named() } else { "this deck".into() };
    let of = |kind, name| Some((kind, Some(id.to_string()), name));
    match kind {
        "guide" => of(MemoryKind::Guide, deck),
        "notes" => of(MemoryKind::Deck, deck),
        "web" => {
            let name = web_named(app, id).unwrap_or_else(|| "this web".into());
            of(MemoryKind::Web, name)
        }
        _ => None,
    }
}

/// `files.memoryToChange(kind, id, name)`: it as it is kept, or blank under its own title; refused where it cannot be read.
fn kept(app: &App, (kind, id, name): &Target) -> Result<MemoryDoc, String> {
    let read = files::known(app, &ai_memory::path(*kind, id.as_deref()))?;
    Ok(read.map_or_else(|| MemoryDoc::blank(&ai_memory::title(*kind, name)), |text| ai_memory::parse(&text)))
}

// ---- writing it ----------------------------------------------------------------------------------------------------

/// `AiCodeTools.admittedSource`: whether a package's answer may prove a number, its file admitted on this device as it
/// is, and its number checked a second way.
pub(super) fn admitted_source(app: &App, deck: &str, content: &str) -> bool {
    let code = evidence::code_of(content);
    let Some((name, rest)) = code.split_once('@') else { return false };
    let Some((version, hash)) = rest.split_once('#') else { return false };
    let Some(version) = kotlin::to_int_or_null(version) else { return false };
    let Some(text) = files::read(app, &code_package::version(deck, name, version)) else { return false };
    let records = code_tools::read_admitted(files::read(app, &code_tools::admitted_path(deck)).as_deref());
    code_tools::hash(&text).get(..12) == Some(hash) && code_tools::vouches_here(&records, &text)
}

/// The deck's own print, on the builder or not: a proof made off another deck must still go stale when it changes.
fn printed(app: &App, of: &str) -> Result<String, String> {
    if app.builder.deck_id.as_deref() == Some(of) {
        return Ok(print(&app.builder.cards, &app.builder.deck));
    }
    Ok(stored(app, of)?.map(|d| print(&app.builder.cards, &d.entry.deck)).unwrap_or_default())
}

/// The rates the app measured of a deck's lines, on the deck as it is.
pub(super) fn measured(app: &App, of: &str) -> Result<Vec<Source>, String> {
    let checks = brain_checks::read(files::read(app, &brain_checks::path(of)).as_deref());
    Ok(brain_checks::sources(&checks, &printed(app, of)?))
}

/// The guide's ledger after a write: each new entry judged against what the conversation computed and what the person said; an
/// entry that kept a number from the one it replaces, or from the guide as it was, keeps that number's proof. What is wrong is
/// the refusal, in words for Ai.
fn prove(
    desk: &Desk<'_>,
    of: &str,
    (before, after): (&[String], &[String]),
    replaced: Option<&str>,
) -> Result<Vec<Proven>, String> {
    let app = &*desk.app;
    let was = files::known_as(app, &ledger::path(of), ledger::read_or_none)?;
    let printed = printed(app, of)?;
    // What the guide already held is a source for the numbers it keeps, and so are the rates measured on this deck as it is.
    let mut sources = evidence::sources(desk.proof());
    sources.extend(measured(app, of)?);
    sources.push(Source::new(evidence::CARRIED, "", &before.join("\n")));
    let held: std::collections::HashSet<&String> = before.iter().collect();
    // A number kept from the guide lends the proof and status its own record had, never more.
    let records: Vec<Proven> =
        was.iter().filter(|r| Some(r.entry.as_str()) == replaced || held.contains(&r.entry)).cloned().collect();
    let code = desk.prefs().code_proofs;
    let admitted = |s: &Source| code && admitted_source(app, of, &s.content);
    let mut next = ledger::prune(&was, after);
    for entry in after.iter().filter(|e| !held.contains(e)) {
        if let Some(why) = disputed::refusal(entry, desk.proof()) {
            return Err(why);
        }
        match evidence::judge(entry, &sources, &printed, now(), &records, &admitted) {
            Verdict::Words => {}
            Verdict::Refused(why) => return Err(why),
            Verdict::Proved(proven) => next = ledger::put(&next, proven, replaced),
        }
    }
    // The person turned Ai's code off as a proof: nothing it vouched for stands checked.
    Ok(if code { next } else { evidence::code_off(&next) })
}

/// The rules made of Ai's mistakes, asked of what is new of a deck's guide or of its notes.
fn by_the_rules(
    desk: &mut Desk<'_>,
    of: &str,
    (before, after): (&MemoryDoc, &MemoryDoc),
    i: &Object,
) -> Result<(), String> {
    let mut rules = lint::of(desk.app, of)?;
    let heard = lint::said_in(desk.proof());
    rules.hears(desk.app, &heard);
    let fresh: Vec<String> = after.entries.iter().filter(|e| !before.entries.contains(e)).cloned().collect();
    let broken = rules.asks(desk.app, &claim::of_words(fresh, Vec::new()));
    let scope = tool_spec::string(i, "scope").unwrap_or("guide");
    rules.keep(desk.app, &format!("memory:{scope}"), &lint::call(desk.caller, of, "memory", i))?;
    if broken.is_empty() { Ok(()) } else { Err(format!("Not saved: {}", broken.join(" "))) }
}

/// The deck whose rules are asked of what is written to `on`. A deck in a web has its notes in the web's file, and its rules are its own
/// there too.
fn whose_rules(desk: &Desk<'_>, on: &Target, in_web: bool) -> Option<String> {
    match on.0 {
        MemoryKind::Guide | MemoryKind::Deck => on.1.clone(),
        MemoryKind::Web if in_web => match &desk.caller.read_back {
            Some(back) => back.about.as_ref().and_then(|stood| stood.deck.clone()),
            None => desk.app.builder.deck_id.clone(),
        },
        _ => None,
    }
}

fn memory(desk: &mut Desk<'_>, action: &str, scope: &str, i: &Object) -> Told {
    let no = |why: &str| Ok(Answer::fail(why));
    let (text, old) = (tool_spec::string(i, "text"), tool_spec::string(i, "old_text"));
    let studying = desk.caller.study.is_some();
    // No notes on the person and no lessons of Ai's from someone else's words.
    if studying && scope != "guide" {
        return no("A course study writes the deck's guide only.");
    }
    // An agent's write lands where its claim was judged, whatever is open now.
    let on = if let Some(on) = tool_spec::string(i, claim_scope::PINNED) {
        match pinned_target(desk.app, on) {
            Some(on) => on,
            None => return no("Nothing to write to."),
        }
    } else {
        match target_now(desk, scope, None) {
            Some(on) => on,
            None => return no(nowhere(desk, scope)),
        }
    };
    let kind = on.0;
    // A deck deleted meanwhile has no file of its own any more, and gets none (B1303).
    if matches!(kind, MemoryKind::Guide | MemoryKind::Deck) && on.1.as_ref().is_some_and(|id| is_gone(desk.app, id)) {
        return no(DECK_IS_GONE);
    }
    // One that is there and cannot be read is not an empty one: nothing is written over it.
    let doc = match kept(desk.app, &on) {
        Ok(doc) => doc,
        Err(why) => return no(&why),
    };
    let in_web = scope == "deck" && kind == MemoryKind::Web;
    let entry = text.map(|t| {
        let stood = desk.caller.read_back.as_ref().and_then(|back| back.about.as_ref());
        let name = stood.map_or_else(|| desk.app.builder.named(), |stood| stood.deck_name.clone());
        if in_web && !t.starts_with('[') { format!("[{name}] {t}") } else { t.to_string() }
    });
    let write = match (action, &entry, old) {
        ("add", Some(entry), _) => ai_memory::add(&doc, entry, kind.limit(), kind.entry_limit()),
        ("add", None, _) => return no("add needs text."),
        ("replace", _, None) => return no("replace needs old_text."),
        ("replace", None, _) => return no("replace needs text."),
        ("replace", Some(entry), Some(old)) => ai_memory::replace(&doc, old, entry, kind.limit(), kind.entry_limit()),
        ("remove", ..) => match old.or(text) {
            Some(old) => ai_memory::remove(&doc, old),
            None => return no("remove needs old_text."),
        },
        ("rewrite", ..) if kind != MemoryKind::Guide => return no("rewrite is for the guide only."),
        // A study is never the person's Refactor guide, whatever the panel shows meanwhile.
        ("rewrite", ..) if studying || desk.mode() != Some(chat::MODE_REFACTOR) => {
            return no("rewrite is for Refactor guide. Here, use replace and remove.");
        }
        ("rewrite", ..) => match text {
            Some(text) => guide_work::rewrite(&doc, text, kind.entry_limit()),
            None => return no("rewrite needs text: the whole guide."),
        },
        _ => return no("Actions: add, replace, remove."),
    };
    let (next, message) = match write {
        MemoryWrite::Done(next, message) => (next, message),
        MemoryWrite::Refused(why) => return no(&why),
    };
    // The guide's numbers carry their proof: one that nobody computed is refused.
    let guide = on.1.clone().filter(|_| kind == MemoryKind::Guide);
    let proofs = match &guide {
        Some(id) => match prove(desk, id, (&doc.entries, &next.entries), old) {
            Ok(proofs) => Some(proofs),
            Err(why) => return no(&why),
        },
        None => None,
    };
    if guide.is_some() && action != "rewrite" {
        // A chat read back is no run of the one on the panel, whose room is its own.
        let run = || desk.talk.room().filter(|_| desk.caller.read_back.is_none());
        let room = desk.caller.study.as_ref().map_or_else(run, |study| study.room.clone());
        if let Some((start, budget, label)) = room
            && let Some(why) = guide_work::refusal(start, next.used(), budget, &label)
        {
            // The run is full, never the guide: the person is told when it ends, and the next one carries on.
            let filled = guide_work::filled(budget, &label);
            match &desk.caller.study {
                Some(study) => study.fill(filled),
                None => desk.talk.guide_filled = Some(filled),
            }
            return no(&why);
        }
    }
    if let Some(id) = whose_rules(desk, &on, in_web)
        && let Err(why) = by_the_rules(desk, &id, (&doc, &next), i)
    {
        return no(&why);
    }
    let app = &*desk.app;
    let path = ai_memory::path(kind, on.1.as_deref());
    files::write(app, &path, &next.render())?;
    if let (Some(proofs), Some(id)) = (proofs, &guide) {
        files::write(app, &ledger::path(id), &ledger::write(&proofs).map_err(|why| why.what)?)?;
    }
    // A study's own change to the guide, written down: its review lists what it wrote, and undoing it takes back nothing else.
    if let Some(study) = &desk.caller.study {
        let of = |doc: &MemoryDoc| [(path.clone(), Some(doc.render()))];
        wrote::add(app, &study.course, memory_review::diff(&of(&doc), &of(&next)))?;
    }
    let summary = match action {
        "add" => format!("Remembered: {}", units(entry.as_deref().unwrap_or_default(), 100)),
        "replace" => "Updated a memory".into(),
        "rewrite" => "Rewrote the guide".into(),
        _ => format!("Forgot: {}", units(old.unwrap_or_default(), 80)),
    };
    Ok(Answer::ok(message, summary))
}

// ---- reading it ----------------------------------------------------------------------------------------------------

fn memory_read(desk: &mut Desk<'_>, scope: &str, i: &Object) -> Answer {
    let string = |key: &str| tool_spec::string(i, key);
    let Some(on) = target_now(desk, scope, string("id")) else {
        return Answer::fail(format!("Nothing in scope for {scope}."));
    };
    let doc = match kept(desk.app, &on) {
        Ok(doc) => doc,
        Err(why) => return Answer::fail(format!("{why} Never take it for empty.")),
    };
    let title = doc.preamble.iter().find_map(|l| l.strip_prefix("# ")).map(|t| kotlin::trim(t).to_string());
    let title = title.unwrap_or_else(|| ai_memory::title(on.0, &on.2));
    let (query, label) = (string("query"), string("label"));
    let (from, count) = (tool_spec::int(i, "from"), tool_spec::int(i, "count"));
    let text = memory_query::read(&doc, &title, query, label, from, count, memory_query::PAGE);
    let how = match (query, label, from) {
        (Some(query), ..) => format!(" for \u{201c}{}\u{201d}", kotlin::trim(query)),
        (_, Some(label), _) => format!(" under {}", kotlin::trim(label)),
        (_, _, Some(from)) => format!(" from entry {from}"),
        _ => String::new(),
    };
    Answer::ok(text, format!("Read {} memory{how}", kotlin::lowercase(on.0.name())))
}

/// Every conversation Ai may read back, the newest first.
fn sessions(app: &App) -> Vec<AiSession> {
    let mut all: Vec<AiSession> = files::all(app, "sessions")
        .iter()
        .filter_map(|text| kotlinx::decode::<AiSession>(text, &SESSION_JSON).ok())
        .filter(chat::readable_by_ai)
        .collect();
    all.sort_by_key(|s| std::cmp::Reverse(s.updated_at));
    all
}

/// The line a turn that holds every word is found by; none for one that does not.
fn found(s: &AiSession, t: &ChatTurn, words: &[&str]) -> Result<Option<String>, String> {
    let person = t.role == Role::User;
    let text = if person { t.person_text() } else { t.text() };
    let lower = kotlin::lowercase(&text);
    if !words.iter().all(|w| lower.contains(w)) {
        return Ok(None);
    }
    let Some(first) = words.first() else { return Err("List is empty.".into()) };
    let at = lower.find(first).map_or(0, |at| kotlin::length(&lower[..at]));
    let all: Vec<u16> = text.encode_utf16().collect();
    let (from, to) = (at.saturating_sub(80), (at + 160).min(all.len()));
    // A text whose small letters are more than its own can put the find past its end.
    let Some(around) = all.get(from..to) else {
        return Err(format!("begin {from}, end {to}, length {}", all.len()));
    };
    Ok(Some(format!(
        "{} \u{201c}{}\u{201d} ({}): \u{2026}{}\u{2026}",
        day(t.at),
        s.title,
        if person { "person" } else { "you" },
        String::from_utf16_lossy(around).replace('\n', " ")
    )))
}

fn session_search(app: &App, query: &str, limit: i32) -> Told {
    let small = kotlin::lowercase(query);
    let words: Vec<&str> = small.split(' ').filter(|w| !kotlin::is_blank(w)).collect();
    let all = sessions(app);
    let (mut hits, mut of) = (Vec::new(), Vec::new());
    for s in &all {
        for (turn, t) in s.turns.iter().enumerate().filter(|(_, t)| !t.is_tool_results() || t.has_queued()) {
            if let Some(line) = found(s, t, &words)? {
                hits.push(line);
                // The last that holds any of them: what was said before a page was read is not taken for what came after.
                let holds = |p: &Part| matches!(p, Part::Text(t) if words.iter().any(|w| kotlin::lowercase(&t.text).contains(w)));
                let part = t.parts.iter().rposition(holds).unwrap_or(t.parts.len());
                let place = Passage { turn, part, theirs: t.role == Role::User, ..Passage::default() };
                of.push((s.id.clone(), place));
            }
        }
    }
    let most = usize::try_from(limit.clamp(1, 40)).unwrap_or(1);
    hits.truncate(most);
    of.truncate(most);
    let said = if hits.is_empty() { format!("Nothing found for \u{201c}{query}\u{201d}.") } else { hits.join("\n") };
    let answer = Answer::ok(said, format!("Searched past conversations for \u{201c}{query}\u{201d}"));
    Ok(Answer { quotes: quoted(all, &of), ..answer })
}

/// The conversations of `all` that an answer gives `passages` of.
fn quoted(all: Vec<AiSession>, passages: &[(String, Passage)]) -> Vec<Quoted> {
    let mut out: Vec<Quoted> = Vec::new();
    for session in all {
        let of: Vec<Passage> =
            passages.iter().filter(|(id, _)| *id == session.id).map(|(_, passage)| passage.clone()).collect();
        if !of.is_empty() {
            out.push(Quoted { session, passages: of });
        }
    }
    out
}

/// The memory files by their paths, the soul aside: the profile, Ai's notes, then each folder's in their names' order.
fn memory_files(app: &App) -> Vec<(String, String)> {
    let mut paths: Vec<String> = [MemoryKind::User, MemoryKind::Agent].map(|k| k.file().to_string()).into();
    for dir in ["decks", "guides", "webs", neue_core::ai::playbook::playbook::DIR] {
        paths.extend(
            files::names(app, dir)
                .into_iter()
                .filter(|n| n.rsplit_once('.').is_some_and(|(name, kind)| kind == "md" && !name.contains('/')))
                .map(|n| format!("{dir}/{n}")),
        );
    }
    paths.into_iter().filter_map(|path| files::read(app, &path).map(|text| (path, text))).collect()
}

/// Words found in this conversation, the part summed up too, in every one, or in everything Ai remembers.
fn recall(desk: &Desk<'_>, query: &str, scope: &str, limit: i32) -> Answer {
    if kotlin::is_blank(query) {
        return Answer::fail("Say what to find.");
    }
    let limit = usize::try_from(limit.clamp(1, 30)).unwrap_or(1);
    let nothing = |place: &str| format!("Nothing {place} \u{201c}{query}\u{201d}.");
    if scope == "memory" {
        let hits = memory_query::search(&memory_files(desk.app), query, limit);
        let said: Vec<String> = hits.iter().map(|h| format!("{} [{}]: {}", h.path, h.number, h.excerpt)).collect();
        let said = if hits.is_empty() {
            nothing("in memory holds")
        } else {
            format!(
                "{}\n(memory_read with the file's scope and from = the number reads an entry whole, with its neighbours.)",
                said.join("\n")
            )
        };
        return Answer::ok(said, format!("Recalled \u{201c}{query}\u{201d} from memory"));
    }
    // A seat's conversation is never read back, stored or open: its reasoning about a hidden hand is its own.
    let current = desk.talk.session.as_ref().filter(|s| chat::readable_by_ai(s));
    let id = current.map(|s| s.id.as_str());
    let mut pool = if scope == "all" { sessions(desk.app) } else { Vec::new() };
    pool.retain(|s| Some(s.id.as_str()) != id);
    pool.extend(current.cloned());
    let hits = context_windows::recall(&pool, query, limit);
    let line = |h: &context_windows::Hit| {
        let place = if Some(h.session.as_str()) == id {
            "this conversation".to_string()
        } else {
            format!("\u{201c}{}\u{201d}", h.title)
        };
        let at = day(h.at.saturating_add((desk.app.zone)(h.at)));
        format!("{at}, {place}, {}: \u{2026}{}\u{2026}", h.speaker(), h.excerpt)
    };
    let said: Vec<String> = hits.iter().map(line).collect();
    let said = if hits.is_empty() { nothing("found for") } else { said.join("\n") };
    let across = if scope == "all" { " across conversations" } else { "" };
    // What this one read is known of whoever speaks in it; an agent of its swarm is given another's words by it.
    let own = id.filter(|_| desk.caller.agent.is_none());
    let others: Vec<(String, Passage)> =
        hits.into_iter().filter(|h| Some(h.session.as_str()) != own).map(|h| (h.session, h.place)).collect();
    let answer = Answer::ok(said, format!("Recalled \u{201c}{query}\u{201d}{across}"));
    Answer { quotes: quoted(pool, &others), ..answer }
}

// ---- skills --------------------------------------------------------------------------------------------------------

/// The skills Ai wrote.
fn own_skills(app: &App) -> Vec<Skill> {
    let one = |name: String| {
        let dir = name.strip_suffix("/SKILL.md")?;
        let text = files::read(app, &format!("skills/{name}"))?;
        if dir.contains('/') { None } else { skills::parse(&text, Some(dir), false) }
    };
    files::names(app, "skills").into_iter().filter_map(one).collect()
}

/// `ai.skills()`: the app's own, each in Ai's version where it wrote one, and Ai's others.
pub(crate) fn all_skills(app: &App) -> Vec<Skill> {
    skills::merge(&built_in_skills::up_to(PHASE), &own_skills(app))
}

fn skill_view(app: &App, name: &str) -> Answer {
    let (all, slug) = (all_skills(app), skills::slug(name));
    if let Some(skill) = all.iter().find(|s| s.name == slug) {
        return Answer::ok(&skill.body, format!("Read the skill {}", skill.name));
    }
    let names: Vec<&str> = all.iter().map(|s| s.name.as_str()).collect();
    Answer::fail(format!("No skill {name}. Skills: {}.", names.join(", ")))
}

fn skill_manage(desk: &mut Desk<'_>, i: &Object) -> Reply {
    let name = match super::must(i, "name") {
        Ok(name) => skills::slug(name),
        Err(why) => return Reply::Threw(why),
    };
    if name.is_empty() {
        return Answer::fail("A skill needs a name.").into();
    }
    // A skill of the app's name stands in for the app's own from then on: the person says yes first.
    let built_in = built_in_skills::all().into_iter().find(|s| s.name == name);
    let changes = matches!(tool_spec::string(i, "action"), Some("create" | "patch"));
    if let Some(built_in) = built_in.filter(|_| changes && !desk.prefs().always_allow) {
        let ai = desk.name();
        let asked = Asked::Confirm {
            title: format!("Change how {ai} does \u{201c}{name}\u{201d}?"),
            detail: format!(
                "\u{201c}{name}\u{201d} is one of the app's own skills: {}. {ai}'s version is used in its place from now on, until it is deleted.",
                built_in.description.trim_end_matches('.')
            ),
            action: "skill_manage".into(),
            whole: String::new(),
        };
        let input = i.clone();
        let then = move |desk: &mut Desk<'_>, said: Said| {
            if said == Said::Confirmed(true) {
                return manage(desk, &name, &input).into();
            }
            Answer::fail(format!("The person said no: {name} stays the app's. Don't change it unless they ask.")).into()
        };
        return Reply::Asks(asked, Box::new(then));
    }
    manage(desk, &name, i).into()
}

/// In whose name a skill is changed, the kind of conversation it is in and which one.
fn whose(desk: &Desk<'_>) -> (&'static str, String, String) {
    if desk.caller.operator.is_some() {
        return (skill_versions::CLAUDE, String::new(), String::new());
    }
    if let Some(agent) = &desk.caller.agent {
        return (skill_versions::CREW, MODE_AGENT.to_string(), agent.crew.clone());
    }
    let session = desk.talk.session.as_ref().map(|s| (s.mode.clone(), s.id.clone()));
    let (mode, id) = session.unwrap_or_default();
    (skill_versions::AI, mode, id)
}

fn manage(desk: &Desk<'_>, name: &str, i: &Object) -> Told {
    let app = &*desk.app;
    let (by, mode, session) = whose(desk);
    let no = |why: &str| Ok(Answer::fail(why));
    let string = |key: &str| tool_spec::string(i, key);
    let own = own_skills(app).into_iter().find(|s| s.name == name);
    let why = string("why").unwrap_or_default();
    let change = |how: &str, text: Option<&str>| {
        let root = app.folder.as_ref().ok_or("there is no folder to keep it in")?;
        let of = Change { at: now(), by, how, why, mode: &mode, session: &session, text };
        skill_files::change(root, name, &of)
    };
    let save = |skill: &Skill| change(skill_versions::WROTE, Some(&skill.render()));
    match string("action") {
        Some("create") => {
            let Some(body) = string("body") else { return no("create needs body.") };
            let Some(description) = string("description") else { return no("create needs description.") };
            let (name, description, body) = (name.to_string(), description.to_string(), body.to_string());
            save(&Skill { name: name.clone(), description, body, built_in: false })?;
            Ok(Answer::ok(format!("Saved the skill {name}."), format!("Wrote the skill {name}")))
        }
        Some("patch") => {
            let Some(base) = own.or_else(|| all_skills(app).into_iter().find(|s| s.name == name)) else {
                return no(&format!("No skill {name}."));
            };
            let Some(old) = string("old_text") else { return no("patch needs old_text.") };
            let Some(new) = string("new_text") else { return no("patch needs new_text.") };
            if !base.body.contains(old) {
                return no(&format!("That text is not in {name}."));
            }
            let description = string("description").map_or_else(|| base.description.clone(), String::from);
            save(&Skill { body: base.body.replace(old, new), description, built_in: false, ..base })?;
            Ok(Answer::ok(format!("Improved {name}."), format!("Improved the skill {name}")))
        }
        Some("delete") => {
            if own.is_none() {
                return no(&format!("Only your own skills can be deleted; {name} is the app's."));
            }
            change(skill_versions::DELETED, None)?;
            for file in files::names(app, &format!("skills/{name}")) {
                files::delete(app, &format!("skills/{name}/{file}"));
            }
            Ok(Answer::ok(format!("Deleted {name}."), format!("Deleted the skill {name}")))
        }
        _ => no("Actions: create, patch, delete."),
    }
}

// ---- cards read off a picture --------------------------------------------------------------------------------------

fn resolve_cards(app: &App, lines: &[&Object]) -> Answer {
    if lines.is_empty() {
        return Answer::fail("Give the cards you read.");
    }
    let read = |o: &&Object| {
        let name = tool_spec::string(o, "name")?.to_string();
        let section = tool_spec::string(o, "section").map(String::from);
        Some(read_cards::Read { name, count: tool_spec::int(o, "count").unwrap_or(1), section })
    };
    let read: Vec<read_cards::Read> = lines.iter().take(80).filter_map(read).collect();
    let matches: Vec<_> = read.iter().map(|r| read_cards::resolve(r, &app.builder.cards)).collect();
    let unsure = matches.iter().filter(|m| !m.sure()).count();
    let check = if unsure > 0 { format!(", {unsure} to check") } else { String::new() };
    Answer::ok(read_cards::describe(&matches), format!("Read {} cards off the picture{check}", matches.len()))
}

// ---- the report ----------------------------------------------------------------------------------------------------

fn session_report(desk: &mut Desk<'_>, i: &Object) -> Told {
    let (Some(about), name) = self::about(desk) else {
        return Ok(Answer::fail("There is no saved deck open to report on."));
    };
    if is_gone(desk.app, &about) {
        return Ok(Answer::fail(DECK_IS_GONE));
    }
    let app = &*desk.app;
    let Some(s) = &desk.talk.session else { return Ok(Answer::fail("There is no session to report on.")) };
    let text = |key: &str| tool_spec::string(i, key).unwrap_or_default().to_string();
    let score = |key: &str| session_report::score(tool_spec::double(i, key));
    let builder = &app.builder;
    let here = builder.deck_id.as_ref() == Some(&about) && !builder.deck.main.is_empty();
    // What measured it, counted by the app, beside the scores Ai gives itself.
    let exams = author_exam::read(files::read(app, &author_exam::path(&about)).as_deref());
    let folder = |dir: &str| prep::files(app, &format!("duel/{dir}")).into_iter().map(|(_, text)| text);
    let results: Vec<_> = folder(duel_results::FOLDER).filter_map(|text| duel_results::decode(&text)).collect();
    let reviews: Vec<_> = folder(review::FOLDER).filter_map(|text| review::decode(&text)).collect();
    let foe = s.against_name.as_deref().map(one_line::joined);
    let against = s.against_id.as_deref().map(|id| (id, foe.as_deref()));
    let measured = report_measures::of(&about, &exams, &results, against, &reviews);
    let beside = if measured.is_empty() {
        " Nothing has measured how you play the deck yet, and the report says so beside your scores.".to_string()
    } else {
        let each: Vec<String> = measured.iter().map(|m| format!("{}: {}", m.what, m.value)).collect();
        format!(" Beside your scores it shows what measured you: {}.", each.join("; "))
    };
    let report = session_report::SessionReport {
        deck_id: about.clone(),
        deck_name: name,
        at: now(),
        mode: if chat::DECK_MODES.contains(&s.mode.as_str()) { s.mode.clone() } else { chat::MODE_TUNE.into() },
        intensity: app.settings().ai.tune_intensity.clone(),
        summary: text("summary"),
        learned: tool_spec::strings(i, "learned"),
        insights: tool_spec::strings(i, "insights"),
        open_questions: tool_spec::strings(i, "open_questions"),
        understanding: score("understanding"),
        playing: score("playing"),
        mirror: score("mirror"),
        why: text("why"),
        questions: session_report::questions(&s.turns),
        started_at: s.created_at,
        deck_print: here.then(|| print(&builder.cards, &builder.deck)),
        measured,
        against: s.against_name.as_deref().map(one_line::joined).unwrap_or_default(),
    };
    let path = session_report::path(&about);
    let kept = files::known_as(app, &path, session_report::read_or_none)?;
    let all = session_report::add(&kept, report.clone(), None);
    files::write(app, &path, &session_report::write(&all).map_err(|why| why.what)?)?;
    let summary = format!(
        "Filed the report: understanding {}, playing {}, mirror {}%",
        report.understanding, report.playing, report.mirror
    );
    desk.talk.report = Some(report);
    Ok(Answer::ok(
        format!(
            "Filed. The person gets it as a PDF when the session ends, and the deck's guide shows the scores.{beside}"
        ),
        summary,
    ))
}

// ---- how full it is ------------------------------------------------------------------------------------------------

/// `windowOf(connection)`: how much its model can read, in tokens, as the person said or by its name.
pub(crate) fn window_of(connection: &AiConnection) -> i32 {
    connection.window.filter(|w| *w > 0).unwrap_or_else(|| {
        let local = providers::by_id(Some(&connection.provider)).is_some_and(|p| p.kind == ConnectKind::Local);
        context_windows::of(&connection.provider, &connection.model, local)
    })
}

/// `reach`: one line on a memory file, how much it holds and how much of it goes in front of Ai.
fn reach(desk: &Desk<'_>, label: &str, kind: MemoryKind, id: Option<&str>, scope: &str) -> Option<String> {
    let doc = ai_memory::parse(&files::read(desk.app, &ai_memory::path(kind, id))?);
    if doc.entries.is_empty() {
        return None;
    }
    let sized = |e: &String| i32::try_from(kotlin::length(e)).unwrap_or(i32::MAX).wrapping_add(3);
    let chars = doc.entries.iter().map(sized).fold(0, i32::wrapping_add);
    let room = memory_budget::chars(kind, desk.prefs().connection().map_or(0, window_of));
    let words = |n: i32| format!("{} tokens", context_windows::words(i64::from(n / 4)));
    let entries = doc.entries.len();
    Some(if chars <= room {
        format!("- {label}: {entries} entries, about {}, all in front of you.", words(chars))
    } else {
        format!(
            "- {label}: {entries} entries, about {}; its room here is about {}, so you are shown the most relevant and the index line \u{2014} the rest through memory_read scope {scope} or recall scope memory.",
            words(chars),
            words(room)
        )
    })
}

/// `memoryReport()`: what memory is in reach.
fn memory_report(desk: &mut Desk<'_>) -> Vec<String> {
    let here = policy::scope_on(desk.app, desk.caller.about.as_ref());
    let mut lines = vec![
        reach(desk, "Your profile (user)", MemoryKind::User, None, "user"),
        reach(desk, "Your notes (agent)", MemoryKind::Agent, None, "agent"),
    ];
    if let Some(s) = here {
        let word = if s.kind == MemoryKind::Web { "web" } else { "deck" };
        lines.push(reach(desk, &format!("Notes on {} ({word})", s.name), s.kind, Some(&s.id), word));
    }
    let session = desk.talk.session.as_ref();
    let builder = &desk.app.builder;
    let of = session.and_then(|s| s.deck_id.clone()).or_else(|| builder.deck_id.clone());
    let name = session.and_then(|s| s.deck_name.as_deref().map(one_line::joined)).unwrap_or_else(|| builder.named());
    if let Some(of) = of {
        lines.push(reach(desk, &format!("The guide to {name} (guide)"), MemoryKind::Guide, Some(&of), "guide"));
    }
    lines.into_iter().flatten().collect()
}

/// `compactRefusal()`: why nothing here can sum up the conversation's start; none when it can.
fn compact_refusal(desk: &Desk<'_>) -> Option<String> {
    if desk.talk.session.is_none() {
        return Some("There is no conversation to summarise.".into());
    }
    let Some(connection) = desk.prefs().connection() else {
        return Some("Nothing can summarise the conversation: no connection is set up.".into());
    };
    let by = providers::by_id(Some(&connection.provider))?;
    matches!(by.wire, Wire::ClaudeCli | Wire::CodexCli)
        .then(|| format!("{} keeps its own history and compacts it itself: nothing here can.", by.label))
}

/// `contextReport()`.
fn context_report(desk: &mut Desk<'_>) -> String {
    let memory = memory_report(desk);
    let Some(s) = &desk.talk.session else { return "No conversation yet.".into() };
    let words = context_windows::words;
    let connection = desk.prefs().connection();
    let tools: Vec<ToolSpec> = super::offered(desk.app, desk.talk).into_iter().cloned().collect();
    let used = context_windows::total(s, &tools);
    let window = connection.map_or(0, window_of);
    let wire = connection.and_then(|c| providers::by_id(Some(&c.provider))).map(|p| p.wire);
    let mut out = Vec::new();
    if matches!(wire, Some(Wire::ClaudeCli | Wire::CodexCli)) {
        out.push("This connection's app keeps its own history and compacts it itself; the numbers below are the app's estimate.".to_string());
    }
    let share = if window > 0 { format!(" ({}%)", used.wrapping_mul(100) / i64::from(window)) } else { String::new() };
    let how = if s.context > 0 { ", as the provider counted last round." } else { ", estimated." };
    out.push(format!("Context: {} of {} tokens{share}{how}", words(used), words(i64::from(window))));
    for slice in context_windows::breakdown(s, &tools, s.context) {
        out.push(format!("- {}: {}", slice.label, words(slice.tokens)));
    }
    if !memory.is_empty() {
        out.push("Memory in reach:".into());
        out.extend(memory);
    }
    if s.summarized > 0 {
        out.push(format!(
            "The first {} messages are summarised ({} characters); recall finds their words.",
            s.summarized,
            kotlin::length(&s.summary)
        ));
    }
    if s.carried_from.is_some() {
        out.push("This conversation carries on from an earlier one, whose summary it holds.".into());
    }
    if s.cleared_before > 0 {
        out.push(format!("Tool results before message {} are sent cut short.", s.cleared_before));
    }
    let cost = s.usage.cost_usd.map(|c| format!(", about ${}", fixed(c, 2))).unwrap_or_default();
    out.push(format!(
        "Spent in this conversation: {} read, {} written{cost}.",
        words(s.usage.read()),
        words(s.usage.output)
    ));
    kotlin::trim_end(&out.join("\n")).to_string()
}
