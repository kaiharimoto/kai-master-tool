//! A deck's library of code Ai wrote (`AiCodeTools.kt`, `W.md` §5.2): a package proposed, admitted on this device, run and put
//! where it belongs. The list is [`super::roles`]'.
//!
//! - **Admitted here, by its file's hash.** The gates run in the World's own engine and then a critic reads it, who may only veto
//!   it. The record stays on this device; one that came from elsewhere, or a file changed by a letter, is not admitted.
//! - **It reads cards, decks and lists, and nothing that changes**: no file of a world's, no game, nothing Ai knows. A package
//!   whose answer could change after it was admitted would prove any number.
//! - Every file is written by the window, so that two at once never lose one another's record; the gates run away from it.

use std::sync::Arc;

use neue_core::ai::code::admission::{self, Admission, Ran};
use neue_core::ai::code::code_package::{self, CodePackage};
use neue_core::ai::code::{agent_recipe, code_critic, code_reading, code_tools, package_harness};
use neue_core::ai::crew::agent_role::AgentRole;
use neue_core::ai::evidence::{evidence, ledger};
use neue_core::ai::helping::{Asker, Ending, Models};
use neue_core::ai::tool_spec;
use neue_core::cards::banlists::BanlistHistory;
use neue_core::json::{Element, Object, to_text};
use neue_core::kotlin;
use neue_core::model::card::{Card, Format};
use neue_core::model::deck::DeckEntry;
use neue_core::world::world_api::WorldHost;
use neue_script::{Ears, Host, Limits, Script};

use super::crews::Waits;
use super::helpers::Helpers;
use super::{Answer, Desk, Reply, files, units};
use crate::library::now;
use crate::shell::App;
use crate::world::on_worlds;

/// `RUN_MS`: one run of a package.
const RUN_MS: u64 = 30_000;
/// `GATE_MS`: one run of the gates'; what admitting takes in all is [`admission`]'s to bound.
const GATE_MS: u64 = 10_000;
/// `MAX_LINES`: the most of what a package prints that is told.
const LINES: usize = 60;

/// `cardsAndDecks(base)`: what a package reads of the app.
struct CardsAndDecks(Host);

impl WorldHost for CardsAndDecks {
    fn card_by_id(&self, id: i32) -> Option<&Card> {
        self.0.card_by_id(id)
    }

    fn card_named(&self, name: &str) -> Option<&Card> {
        self.0.card_named(name)
    }

    fn search(&self, query: &str, limit: i32) -> Vec<&Card> {
        self.0.search(query, limit)
    }

    fn deck(&self, id: Option<&str>) -> Option<DeckEntry> {
        self.0.deck(id)
    }

    fn decks(&self) -> Vec<DeckEntry> {
        self.0.decks()
    }

    fn groups(&self, deck: &str) -> Vec<(String, Vec<i32>)> {
        self.0.groups(deck)
    }

    fn banlists(&self, region: Format) -> Option<&BanlistHistory> {
        self.0.banlists(region)
    }
}

/// The app as a package reads it now; a call that may reach nothing outside has the banlists as they are kept.
fn host(desk: &mut Desk<'_>) -> Host {
    let kept = desk.caller.within.kept_lists;
    let read = on_worlds(desk.app, |w, app| {
        w.kept_lists = kept;
        let read = w.host_now(app);
        w.kept_lists = false;
        read
    });
    Arc::new(CardsAndDecks(read))
}

/// `sandboxed(host, code, millis)`: `code` in the World's engine, with its limits of steps, time and memory.
fn sandboxed(host: &Host, code: &str, millis: u64, ending: &Ending) -> Ran {
    let ends = ending.clone();
    let ears = Ears { stop: Arc::new(move || ends.over()), ..Ears::default() };
    let limits = Limits { millis, ..Limits::default() };
    let ran = neue_script::run(limits, Script { code, name: "package.js", data: true }, host, &ears);
    let timed_out = !ran.ok && ran.err.starts_with("Stopped");
    Ran { data: ran.data, err: if ran.ok { String::new() } else { ran.err }, timed_out }
}

/// A package as it is kept: which, its file's words and what they say.
struct Kept {
    deck: String,
    text: String,
    p: CodePackage,
}

impl Kept {
    /// "name@version".
    fn called(&self) -> String {
        format!("{}@{}", self.p.name, self.p.version)
    }
}

/// What a package's gates are run with, away from the window.
struct Judging {
    p: CodePackage,
    host: Host,
    phone: bool,
}

impl Judging {
    /// `admit(deck, p, text)`, but for keeping the record: the gates here, then the critic when they passed.
    fn admit(&self, models: &dyn Models, by: &Asker, ending: &Ending) -> Option<Admission> {
        let run = |code: &str| sandboxed(&self.host, code, GATE_MS, ending);
        let gates = admission::admit(&self.p, run, self.phone, now(), now);
        if ending.over() {
            return None;
        }
        if !gates.passed() {
            return Some(Admission { author: self.p.model.clone(), ..gates });
        }
        let verdict = models.critic(by, (&self.p, &gates), ending)?;
        Some(code_critic::judged(&gates, &verdict, &self.p.model))
    }
}

/// The record of what came of admitting `kept`, by its file's hash, beside the others' as they are now.
fn keep(app: &App, kept: &Kept, admitted: &Admission) -> Result<(), String> {
    let path = code_tools::admitted_path(&kept.deck);
    let mut records = code_tools::read_admitted(files::known(app, &path)?.as_deref());
    let hash = code_tools::hash(&kept.text);
    records.0.retain(|(had, _)| *had != hash);
    records.0.push((hash, admitted.clone()));
    files::write(app, &path, &code_tools::write_admitted(&records))
}

fn admitted_here(app: &App, kept: &Kept) -> Option<Admission> {
    let records = code_tools::read_admitted(files::read(app, &code_tools::admitted_path(&kept.deck)).as_deref());
    code_tools::admitted_here(&records, &kept.text).cloned()
}

/// `inUse(deck, name)`: the package in use, or why there is none.
fn in_use(app: &App, deck: &str, name: &str) -> Result<Kept, String> {
    let manifest = code_package::read_manifest(files::read(app, &code_package::manifest(deck)).as_deref())
        .ok_or("The library's manifest could not be read.")?;
    let version = manifest.in_use.0.iter().find(|(n, _)| n == name).map(|(_, v)| *v);
    let version = version.ok_or_else(|| format!("No package {name} is in use for this deck: code_list lists them."))?;
    let text = files::read(app, &code_package::version(deck, name, version))
        .ok_or_else(|| format!("{name}@{version} is named in use but its file is missing here (not synced yet?)."))?;
    let p = code_package::read(Some(&text)).ok_or_else(|| format!("{name}@{version} could not be read."))?;
    Ok(Kept { deck: deck.to_string(), text, p })
}

/// `restale(deck)`: after a package came into use, and after a review took one back, the numbers of packages no longer in use, not admitted here, or with no number of
/// their own checked, made stale in the deck's ledger.
pub(crate) fn restale(app: &App, deck: &str) -> Result<(), String> {
    // With no manifest nothing is in use: the first package taken back leaves none. One that is there and does not read just now
    // says nothing of what is, nor does a package's file: the ledger is left as it is, for nothing makes a number checked again.
    let kept = files::known(app, &code_package::manifest(deck))?;
    let manifest = code_package::read_manifest(kept.as_deref());
    if kept.is_some() && manifest.is_none() {
        return Err("the list of the deck's packages does not read".into());
    }
    let kept = files::known(app, &code_tools::admitted_path(deck))?;
    let records = code_tools::read_admitted(kept.as_deref());
    if records.0.is_empty() && kept.is_some_and(|text| kotlin::trim(&text) != "{}") {
        return Err("the list of what this device admitted does not read".into());
    }
    let mut mounted = Vec::new();
    for (name, version) in manifest.iter().flat_map(|m| &m.in_use.0) {
        let Some(text) = files::known(app, &code_package::version(deck, name, *version))? else { continue };
        if code_tools::vouches_here(&records, &text) {
            mounted.push(format!("{name}@{version}#{}", units(&code_tools::hash(&text), 12)));
        }
    }
    let path = ledger::path(deck);
    let was = ledger::read(files::known(app, &path)?.as_deref());
    let next = evidence::unmounted(&was, &mounted);
    if next == was {
        return Ok(());
    }
    files::write(app, &path, &ledger::write(&next).map_err(|why| format!("{why:?}"))?)
}

/// The first gate that did not pass, in words.
fn failed(a: &Admission) -> String {
    let gate = a.gates.iter().find(|g| !g.ok);
    let words = gate.map(|g| g.words.as_str()).filter(|w| !kotlin::is_blank(w)).map(|w| format!(": {w}"));
    format!("{}{}", gate.map_or("null", |g| g.name.as_str()), words.unwrap_or_default())
}

/// `code_propose`, `code_run`, `code_admit` and `code_apply`; none for another tool.
pub(super) fn answer(helpers: &Helpers, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Result<Reply, String>> {
    if !["code_propose", "code_run", "code_admit", "code_apply"].contains(&name) {
        return None;
    }
    let named = tool_spec::string(i, "deck_id").filter(|id| !kotlin::is_blank(id) && *id != "open");
    let Some(library) = named.map(str::to_string).or_else(|| desk.app.builder.deck_id.clone()) else {
        let why = "The builder's deck is not saved yet: a code library belongs to a saved deck.";
        return Some(Ok(Answer::fail(why).into()));
    };
    let of = |key: &str| tool_spec::string(i, key).unwrap_or_default();
    Some(match name {
        "code_propose" => propose(helpers, desk, &library, i),
        "code_admit" => admits(helpers, desk, &library, of("name")),
        "code_run" => ran(helpers, desk, (&library, of("name"), of("args")), |_, _, ran| Ok(told(&ran))),
        _ => ran(helpers, desk, (&library, of("name"), of("args")), |app, kept, ran| apply(app, kept, &ran)),
    })
}

/// `propose(…)`: a new version written, and admitted when it passes.
fn propose(helpers: &Helpers, desk: &mut Desk<'_>, library: &str, i: &Object) -> Result<Reply, String> {
    let of = |key: &str| tool_spec::string(i, key).unwrap_or_default().to_string();
    let fail = |why: String| Ok(Answer::fail(why).into());
    let (path, name) = (of("path"), of("name"));
    let read = |app: &mut App, path: &str| on_worlds(app, |worlds, _| worlds.read(path));
    let Some(main) = read(desk.app, &path) else {
        return fail(format!("No file {path} in the open world: world_write it first."));
    };
    let beside = format!("{}.test.js", path.strip_suffix(".js").unwrap_or(&path));
    let tests = read(desk.app, &beside).unwrap_or_default();
    if !code_package::valid_name(&name) {
        return fail("A package's name is letters, digits and _, starting with a letter.".to_string());
    }
    if kotlin::is_blank(&main) {
        return fail("The file is empty: main(args, ygo) is what a package is.".to_string());
    }
    let mut newest = 0;
    while files::there(desk.app, &code_package::version(library, &name, newest + 1)) {
        newest += 1;
    }
    // Who wrote it: the model of the connection this call came on, an agent's own.
    let author = connection(desk).map(|c| c.model).unwrap_or_default();
    let example = Some(of("example")).filter(|e| !kotlin::is_blank(e)).unwrap_or_else(|| "{}".to_string());
    let p = CodePackage {
        name,
        version: newest + 1,
        kind: of("kind"),
        summary: of("summary"),
        main,
        tests,
        example,
        deck_print: String::new(),
        library: String::new(),
        admitted: None,
        parent: (newest > 0).then_some(newest),
        why: String::new(),
        by: "ai".to_string(),
        model: author,
        at: now(),
    };
    // Never admitted past a critic that read only part of it.
    if let Some(why) = code_critic::too_long(&p) {
        return fail(format!("Not written: {why}. Split it into packages."));
    }
    if let Some(why) = code_package::refusal(&p, |path| files::there(desk.app, path), library) {
        return fail(why);
    }
    let kept = Kept { deck: library.to_string(), text: code_package::write(&p), p };
    files::write(desk.app, &code_package::version(library, &kept.p.name, kept.p.version), &kept.text)?;
    judge(helpers, desk, kept, |app, kept, a| {
        let called = kept.called();
        let gate = |g: &admission::Gate| {
            let words = if kotlin::is_blank(&g.words) { String::new() } else { format!(": {}", g.words) };
            format!("{}{}{words}", if g.ok { "Passed: " } else { "Failed: " }, g.name)
        };
        let gates = a.gates.iter().map(gate).collect::<Vec<_>>().join("\n");
        let missed = a.survivors.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
        let missed = if missed.is_empty() { missed } else { format!("; missed: {missed}") };
        let mutants = if a.mutants > 0 {
            format!("\nMutants caught: {} of {}{missed}", a.killed, a.mutants)
        } else {
            String::new()
        };
        let flags = if a.flags.is_empty() { String::new() } else { format!("\nNoticed: {}", a.flags.join(", ")) };
        if !a.passed() {
            let said = format!(
                "{called} written, not admitted:\n{gates}{mutants}{flags}\nFix it and propose again (a new version)."
            );
            return Ok(Answer { is_error: true, ..Answer::ok(said, format!("{called} not admitted")) });
        }
        let at = code_package::manifest(&kept.deck);
        let Some(mut manifest) = code_package::read_manifest(files::known(app, &at)?.as_deref()) else {
            let why = format!("The library's manifest could not be read; {called} was admitted but is not in use.");
            return Ok(Answer::fail(why));
        };
        match manifest.in_use.0.iter_mut().find(|(name, _)| *name == kept.p.name) {
            Some((_, version)) => *version = kept.p.version,
            None => manifest.in_use.0.push((kept.p.name.clone(), kept.p.version)),
        }
        files::write(app, &at, &code_package::write_manifest(&manifest))?;
        restale(app, &kept.deck)?;
        let same = a.same_model_words();
        let alone = if admission::vouches(a) {
            ""
        } else {
            "\nIts numbers prove nothing yet: that takes an example it answers with a number, and a test that holds that \
             number to the app's own maths."
        };
        let said = format!("{called} admitted and in use{same}:\n{gates}{mutants}{flags}{alone}");
        Ok(Answer::ok(said, format!("{called} admitted{same}")))
    })
}

/// The connection this call came on: an agent's own, else the one the answer began on, else the one in use.
fn connection(desk: &Desk<'_>) -> Option<neue_core::stored::generated::AiConnection> {
    let agent = desk.caller.agent.as_ref().and_then(|agent| agent.connection.clone());
    agent.or_else(|| desk.talk.run_connection.clone()).or_else(|| desk.prefs().connection().cloned())
}

/// `kept` put to its gates and the critic away from the window, its record kept, then `says`.
fn judge(
    helpers: &Helpers,
    desk: &mut Desk<'_>,
    kept: Kept,
    says: impl Fn(&App, &Kept, &Admission) -> Result<Answer, String> + 'static,
) -> Result<Reply, String> {
    let judging = Judging { p: kept.p.clone(), host: host(desk), phone: desk.app.builder.form.phone() };
    let on = connection(desk);
    helpers.away(
        desk,
        "a package of code admitted",
        move |models, by, _, ending| judging.admit(models, &Asker { connection: on, ..by.clone() }, ending),
        move |app, a| match keep(app, &kept, &a).and_then(|()| says(app, &kept, &a)) {
            Ok(answer) => answer.into(),
            Err(why) => Reply::Threw(why),
        },
    )
}

/// `admitInUse(library, name)`: one that arrived from another device admitted on this one, or that it was already.
fn admits(helpers: &Helpers, desk: &mut Desk<'_>, library: &str, name: &str) -> Result<Reply, String> {
    let kept = match in_use(desk.app, library, name) {
        Ok(kept) => kept,
        Err(why) => return Ok(Answer::fail(why).into()),
    };
    if let Some(a) = admitted_here(desk.app, &kept) {
        // What a package proved that vouches for nothing now (`admission::vouches`) is proved no longer.
        restale(desk.app, library)?;
        let called = kept.called();
        let said = format!("{called} is already admitted on this device{}.", a.same_model_words());
        return Ok(Answer::ok(said, format!("{called} admitted")).into());
    }
    judge(helpers, desk, kept, |app, kept, a| {
        let called = kept.called();
        if !a.passed() {
            // One let in before may be refused now (`admission::on_nothing`): what it proved is proved no longer.
            restale(app, &kept.deck)?;
            return Ok(Answer::fail(format!("{called} is not admitted on this device: {}.", failed(a))));
        }
        let said = format!("{called} admitted on this device{}.", a.same_model_words());
        Ok(Answer::ok(said, format!("{called} admitted")))
    })
}

/// A package run on `args`, away from the window.
fn once(kept: &Kept, args: &str, host: &Host, ending: &Ending) -> Ran {
    sandboxed(host, &package_harness::run(&kept.p.main, args, package_harness::SEED), RUN_MS, ending)
}

/// `agentRole(library, role)`: "agent:<name>", the recipe its admitted file answers with. Starting one is a write, so one this
/// device has not admitted is put to its gates and the critic here first, and is no agent where they refuse it.
pub(super) fn agent_role(
    helpers: &Helpers,
    desk: &mut Desk<'_>,
    library: &str,
    asked: &str,
) -> Result<Waits<Result<AgentRole, String>>, String> {
    let kept =
        Arc::new(in_use(desk.app, library, kotlin::trim(asked.strip_prefix(agent_recipe::PREFIX).unwrap_or(asked)))?);
    let judging = admitted_here(desk.app, &kept).is_none().then(|| Judging {
        p: kept.p.clone(),
        host: host(desk),
        phone: desk.app.builder.form.phone(),
    });
    let (on, host, its) = (connection(desk), host(desk), kept.clone());
    let mut work = helpers.work(desk, "an agent of Ai's code", move |models, by, _, ending| {
        let judged = match judging {
            Some(judging) => Some(judging.admit(models, &Asker { connection: on, ..by.clone() }, ending)?),
            None => None,
        };
        // One refused is never run.
        let runs = judged.as_ref().is_none_or(Admission::passed);
        Some((judged, runs.then(|| once(&its, "{}", &host, ending))))
    })?;
    Ok(Box::new(move |app| {
        work(app).map(|came| {
            let (judged, ran) = came?;
            if let Some(a) = &judged {
                keep(app, &kept, a)?;
                if !a.passed() {
                    return Err(format!("{} is not admitted on this device: {}.", kept.called(), failed(a)));
                }
            }
            recipe(&kept, &ran.ok_or("It did not run.")?)
        })
    }))
}

/// The role in what an agent package answered.
fn recipe(kept: &Kept, ran: &Ran) -> Result<AgentRole, String> {
    let ran = came(kept, ran, false)?;
    let (name, kind) = (&ran.p.name, &ran.p.kind);
    if kind != "agent" {
        return Err(format!("{name} is a {kind}, not an agent."));
    }
    Ok(agent_recipe::read(ran.answer.as_ref())?.role(name, &ran.p.summary))
}

/// `CodeLibrary.Ran`: what came of a package's run.
struct Came {
    p: CodePackage,
    /// Its file, "name@v#hash".
    code: String,
    answer: Option<Element>,
    words: String,
    /// Whether a number of it may prove anything.
    vouches: bool,
}

/// `ran(library, name, args)`: the package in use run on `args`, only when this device admitted that exact file, then `says`. It is a
/// reading call: it never runs the gates or spends a critic's turn.
fn ran(
    helpers: &Helpers,
    desk: &mut Desk<'_>,
    (library, name, args): (&str, &str, &str),
    says: impl Fn(&App, &str, Came) -> Result<Answer, String> + 'static,
) -> Result<Reply, String> {
    let kept = match in_use(desk.app, library, name) {
        Ok(kept) => kept,
        Err(why) => return Ok(Answer::fail(why).into()),
    };
    let Some(admitted) = admitted_here(desk.app, &kept) else {
        let why = format!(
            "{} is not admitted on this device: code_admit admits it (the gates here, then a critic).",
            kept.called()
        );
        return Ok(Answer::fail(why).into());
    };
    let vouches = admission::vouches(&admitted);
    let args = if kotlin::is_blank(args) { "{}" } else { args }.to_string();
    let (kept, host, library) = (Arc::new(kept), host(desk), library.to_string());
    let its = kept.clone();
    helpers.away(
        desk,
        "a package of code",
        move |_, _, _, ending| Some(once(&its, &args, &host, ending)),
        move |app, out| match came(&kept, &out, vouches) {

            Err(why) => Answer::fail(why).into(),
            Ok(came) => says(app, &library, came).into(),
        },
    )
}

fn came(kept: &Kept, out: &Ran, vouches: bool) -> Result<Came, String> {
    let called = kept.called();
    if out.timed_out {
        let why = out.err.strip_prefix("Stopped: ").unwrap_or(&out.err);
        let why = if kotlin::is_blank(why) { format!("past {} seconds", RUN_MS / 1000) } else { why.to_string() };
        return Err(format!("{called} was stopped by the World's limits \u{2014} {why} Nothing it computed is kept."));
    }
    if !out.err.is_empty() {
        return Err(format!("{called} failed: {}", units(&out.err, 800)));
    }
    let o = out.data.as_ref().and_then(Element::as_object);
    let lines = match o.and_then(|o| o.get("lines")) {
        Some(Element::Array(lines)) => lines.iter().filter_map(|l| l.content().map(str::to_string)).collect(),
        _ => Vec::new(),
    };
    let answer = o.and_then(|o| o.get("answer")).cloned();
    let hash = code_tools::hash(&kept.text);
    // The package as it ran, by its file's hash: what a number written from this answer is proved by. No such line where
    // nothing checked its number, which is said instead.
    let proof =
        if vouches { evidence::code_line(&kept.p.name, kept.p.version, &hash) } else { admission::ALONE.to_string() };
    let mut words = format!("{proof}\n{called}");
    if !lines.is_empty() {
        words += &format!(":\n{}", lines[..lines.len().min(LINES)].join("\n"));
    }
    if lines.len() > LINES {
        words += &format!("\n({} more lines)", lines.len() - LINES);
    }
    let shown = answer.as_ref().map(|answer| {
        let text = to_text(answer);
        if kotlin::length(&text) > 2_000 { format!("{}\u{2026}", units(&text, 2_000)) } else { text }
    });
    words += &format!("\nAnswer: {}", shown.as_deref().unwrap_or("none"));
    // Its lines are its own: one that reads as the app's proof line would vouch in another package's name.
    if !vouches && !evidence::code_of(&words).is_empty() {
        return Err(format!(
            "{called} printed a line only the app writes, one that names a package as proof. Nothing it computed is kept."
        ));
    }
    Ok(Came { p: kept.p.clone(), code: format!("{called}#{}", units(&hash, 12)), answer, words, vouches })
}

fn told(ran: &Came) -> Answer {
    let alone = if ran.vouches { "" } else { ": not checked a second way" };
    Answer::ok(&ran.words, format!("Ran {}@{}{alone}", ran.p.name, ran.p.version))
}

/// `apply(library, name, args)`: a classifier's answer kept as a reading of its own, never part of the event's odds.
fn apply(app: &App, library: &str, ran: &Came) -> Result<Answer, String> {
    let (name, kind) = (&ran.p.name, &ran.p.kind);
    match kind.as_str() {
        "classifier" => {}
        "target" => {
            let why =
                "is a target: the goldfish's targets and the Mapper's presets are not in this version of the app yet.";
            return Ok(Answer::fail(format!("{name} {why}")));
        }
        _ => {
            let why = "code_apply puts a target or a classifier where it belongs; code_run runs the rest.";
            return Ok(Answer::fail(format!("{name} is a {kind}: {why}")));
        }
    }
    let answer = ran.answer.as_ref().and_then(Element::as_object);
    let Some(reading) = answer.and_then(|answer| code_reading::of(&ran.p, &ran.code, answer, now())) else {
        return Ok(Answer::fail(format!("{name}'s answer is not hands to class names.")));
    };
    files::write(app, &code_reading::path(library, name), &code_reading::write(&reading))?;
    let said = format!(
        "Kept as a reading of its own, shown on Prep: {} It is never part of the event's odds.",
        reading.words()
    );
    Ok(Answer::ok(said, format!("Kept {name}'s reading")))
}
