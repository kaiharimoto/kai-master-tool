//! Ai's hands in its World (`AiWorld.kt`, and `AiWorldApps.kt`'s `world_open` and `world_read`): the same holder the person's
//! clicks change, so what it writes is typed into the editor they watch, what it runs prints into their terminal, and what it
//! shows is a page of their Browser. The apps it makes there (`world_app`) come with the window they run in (R7.6c).

use std::fmt::Write as _;
use std::task::Poll;

use neue_core::ai::tool_spec;
use neue_core::duel::effects::fx_library::MOUNT;
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::world::apps::app_manifest::AppManifest;
use neue_core::world::desk::app_ref::{AppRef, BuiltInApp};
use neue_core::world::desk::avatar_pilot::AiDoes;
use neue_core::world::desk::browser_tabs::Opening;
use neue_core::world::desk::desk_model::DeskOp;
use neue_core::world::desk::world_address::{self, WorldAddress};
use neue_core::world::instruments;
use neue_core::world::world::{AI, BoardKind, EventKind, SCOPE_DECK, SCOPE_WEB, World};
use neue_core::world::world_api::Shown;
use neue_core::world::world_codec::{LANG_PY, safe};
use neue_core::world::world_limits::{READ_PAGE, WorldPage};
use neue_script::python;

use super::learn::away;
use super::{Answer, Desk, Group, Reply, Within};
use crate::effects::Effects;
use crate::shell::{App, PageId};
use crate::work::LetGo;
use crate::world::{LineKind, Worlds, Written, on_worlds};

/// The World's tools.
pub(super) struct WorldTools;

const NO_WORLD: &str = "No world is open: world_new makes one.";
/// What a run or a write comes to when the world it was in was shut first.
const SHUT: &str = "The world was closed before that ended.";

/// What Ai is told when the person's own words in the editor could not be saved, so nothing took their place.
const NOT_KEPT: &str = "The person is writing in the Editor and what they typed could not be saved, so nothing was put in its place. \
                        Tell the person.";

type Said = Result<Answer, String>;

/// `AiWorld.CHANGES`: the tools that put something into the open world.
pub(super) const CHANGES: [&str; 5] = ["world_write", "world_run", "world_tool", "world_show", "world_app"];

/// `AiWorld.READS`: the tools that tell of a world: its files, what its runs printed, its apps.
const READS: [&str; 6] = ["world_state", "world_new", "world_read", "world_run", "world_app", "world_open"];

const NOT_SHARED: &str = "Not done: this task read from outside the app, and every world shares that folder. Write in your report what should go there and why, for the person to do.";

/// What a call that is about to run in a world means for it, whoever answers the tool: one of a task that read outside marks the
/// world, before it is changed and whatever comes of the change, and is refused what every world shares, which can be marked for
/// none of them and waits for nobody's Keep.
pub(super) fn before(app: &mut App, name: &str, i: &Object, within: Within) -> Option<String> {
    if !within.read_outside || !CHANGES.contains(&name) {
        return None;
    }
    let path = tool_spec::string(i, "path").filter(|_| within.in_crew && name == "world_write");
    on_worlds(app, |w, _| {
        if path.is_some_and(|p| w.shared(p)) {
            return Some(NOT_SHARED.to_string());
        }
        let open = w.open.as_ref()?.id.clone();
        // One that cannot be marked is not changed: whoever reads it next would take a page's words for the app's.
        w.mark_outside(&open).err()
    })
}

/// A world made by a task that read outside, marked: its title may be a page's words.
pub(super) fn made(app: &mut App, i: &Object) {
    if tool_spec::string(i, "world_id").is_none() {
        on_worlds(app, |w, _| {
            if let Some(open) = w.open.as_ref().map(|w| w.id.clone()) {
                // The next change of it is refused where this could not be written.
                let _ = w.mark_outside(&open);
            }
        });
    }
}

/// `readsOutside`: whether `name` called with `i` reads of a world that may hold words from outside: the one it names, else the
/// one open.
pub(super) fn reads_outside(app: &mut App, name: &str, i: &Object) -> bool {
    if !READS.contains(&name) {
        return false;
    }
    let id = tool_spec::string(i, "world_id");
    on_worlds(app, |w, _| {
        // With none open, the state is every world's title, and one's may be such a task's words.
        if name == "world_state" && id.is_none() && w.open.is_none() {
            return w.list.iter().any(|of| w.marked_outside(&of.id));
        }
        let of = match id {
            Some(id) => w.list.iter().find(|of| of.id == id),
            // A new world holds nothing yet.
            None => w.open.as_ref().filter(|_| name != "world_new"),
        };
        of.is_some_and(|of| w.holds_outside(&of.id))
    })
}

impl Group for WorldTools {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        let kept = desk.caller.within.kept_lists;
        let app = &mut *desk.app;
        // What a script reads of the app is read before the call goes on: it asks for no lists where nothing may be reached.
        if matches!(name, "world_run" | "world_tool" | "run_instrument") {
            on_worlds(app, |w, _| w.kept_lists = kept);
            let reply = ran(app, name, i);
            on_worlds(app, |w, _| w.kept_lists = false);
            return Some(reply);
        }
        let string = |key: &str| tool_spec::string(i, key);
        let int = |key: &str| tool_spec::int(i, key);
        Some(match name {
            "world_state" => told(state(app, string("world_id"))),
            "world_new" => told(make(app, string("title"), string("scope"), string("world_id"))),
            // A card's script is judged by the library, so it is read first.
            "world_write" if tool_spec::string(i, "path").is_some_and(in_library) => {
                let i = i.clone();
                super::effects::read(app, move |app| Ok(write(app, &i)))
            }
            "world_write" => write(app, i),
            "world_read" => told(read(app, string("path").unwrap_or_default(), int("from").unwrap_or(0).max(0))),
            "world_open" => landed(open(app, string("address").unwrap_or_default())),
            "world_show" => landed(show(app, i)),
            _ => return None,
        })
    }
}

/// What runs a script or one of the app's own studies.
fn ran(app: &mut App, name: &str, i: &Object) -> Reply {
    let string = |key: &str| tool_spec::string(i, key);
    match name {
        "world_run" => {
            let seconds = tool_spec::int(i, "seconds").unwrap_or(30);
            run(app, string("path"), string("code"), string("lang"), seconds)
        }
        "world_tool" => tool(app, string("name").unwrap_or_default(), i.get("args")),
        _ => instrument(app, string("name"), i.get("args")),
    }
}

/// An answer, a refusal being one too.
fn told(said: Said) -> Reply {
    said.unwrap_or_else(Answer::fail).into()
}

/// Whether the window Ai goes to is still on its way there.
fn coming(app: &mut App) -> bool {
    on_worlds(app, |w, _| !w.desk.arrived() && w.desk.on_its_way())
}

/// The same, once the window Ai goes to stands there: what it looks at next has it open.
fn landed(said: Said) -> Reply {
    let mut said = Some(said);
    Reply::Waits(Box::new(move |app| {
        if coming(app) {
            return Poll::Pending;
        }
        said.take().map_or(Poll::Pending, |said| Poll::Ready(told(said)))
    }))
}

// ---- looking ---------------------------------------------------------------------------------------------------------

fn state(app: &mut App, id: Option<&str>) -> Said {
    on_worlds(app, |w, app| {
        let of = match id {
            Some(id) => Some(w.list.iter().find(|w| w.id == id).cloned().ok_or_else(|| format!("No world {id}."))?),
            None => w.open.clone(),
        };
        let done = of
            .as_ref()
            .map_or_else(|| "Listed the worlds".to_string(), |w| format!("Looked at \u{201c}{}\u{201d}", w.title));
        Ok(Answer::ok(describe(w, app, of.as_ref()), done))
    })
}

/// `Worlds.describe(w)`: a world as Ai reads it: its files, its boards, its last runs and what is on its desktop; with none, the
/// worlds there are.
fn describe(w: &Worlds, app: &App, of: Option<&World>) -> String {
    let Some(of) = of else {
        if w.list.is_empty() {
            return "No worlds yet: world_new makes one.".into();
        }
        let one = |w: &World| {
            let scope = w.scope.as_ref().map(|s| format!(" | {s}")).unwrap_or_default();
            format!("- {} | {}{scope} | {} boards", w.id, w.title, w.boards.len())
        };
        return format!("Worlds (newest first):\n{}", w.list.iter().map(one).collect::<Vec<_>>().join("\n"));
    };
    let here = w.open.as_ref().is_some_and(|open| open.id == of.id);
    let scope = of.scope.as_ref().map(|s| format!(" ({s})")).unwrap_or_default();
    let mut out =
        format!("World {}: \u{201c}{}\u{201d}{scope}{}.\n", of.id, of.title, if here { ", open" } else { "" });
    let files = if here && !w.files.is_empty() { w.files.join(", ") } else { "none".into() };
    let _ = writeln!(out, "Files: {files}");
    out += if of.boards.is_empty() { "Boards: none\n" } else { "Boards:\n" };
    for b in &of.boards {
        let note = if kotlin::is_blank(&b.note) { String::new() } else { format!(" \u{2014} {}", b.note) };
        let _ = writeln!(out, "- {} | {} | {}{note}", b.id, b.kind, b.title);
    }
    // The activity is the open world's: another is told without it, as it is without its files.
    let runs: Vec<_> = w.activity.iter().filter(|e| here && e.kind == EventKind::Run).collect();
    if !runs.is_empty() {
        out += "Last runs:\n";
    }
    for e in &runs[runs.len().saturating_sub(5)..] {
        let came = e.run.as_ref().map(|r| {
            if !r.ok {
                return format!("error: {}", units(&r.err, 300));
            }
            let lines = kotlin::lines(&r.out);
            units(&lines[lines.len().saturating_sub(3)..].join(" / "), 300)
        });
        let _ = writeln!(out, "- {}: {}", e.text, came.unwrap_or_default());
    }
    if here {
        out += &describe_desk(w);
    }
    let python = if !python::POSSIBLE {
        "not on this device"
    } else if app.settings().world.python {
        "on"
    } else {
        "off (the person allows it in Settings)"
    };
    out + "Python: " + python
}

/// `describeDesk()`: the apps made here, the Browser's tabs and the windows open. Which of the apps runs, and what one threw,
/// come with them (R7.6c).
fn describe_desk(w: &Worlds) -> String {
    let (desk, apps) = (&w.desk.desk, &w.desk.apps);
    let mut out = "\n".to_string();
    out += if apps.is_empty() {
        "Apps: none yet. world_app make builds one when the person will use it again.\n"
    } else {
        "Apps (world://apps/<slug> opens one):\n"
    };
    for m in apps {
        let about =
            if kotlin::is_blank(&m.description) { String::new() } else { format!(" \u{2014} {}", m.description) };
        let _ = writeln!(out, "- {} | {} | {} | v{}{about}", m.slug, m.title(), m.kind, m.version);
    }
    let tabs = &desk.tabs;
    if !tabs.tabs.is_empty() {
        out += "Browser tabs:\n";
    }
    for t in &tabs.tabs {
        let board = match t.parsed() {
            WorldAddress::Board(id) => w.open.as_ref().and_then(|w| Some(w.board(&id)?.title.clone())),
            _ => None,
        };
        let board = board.map(|title| format!(" \u{201c}{title}\u{201d}")).unwrap_or_default();
        let selected = if tabs.selected.as_ref() == Some(&t.id) { " (selected)" } else { "" };
        let kept = if t.kept { " (kept)" } else { "" };
        let _ = writeln!(out, "- {}{board}{selected}{kept}", t.address);
    }
    let made = apps.iter().map(|m| AppRef::Made(m.slug.clone()));
    let open: Vec<String> = BuiltInApp::ENTRIES.into_iter().map(BuiltInApp::app).chain(made).map(|a| a.key()).collect();
    let open: Vec<String> = open.into_iter().filter(|key| desk.is_open(key)).collect();
    if !open.is_empty() {
        let _ = writeln!(out, "Windows open: {}", open.join(", "));
    }
    out
}

/// `take(n)`: as many UTF-16 units.
fn units(text: &str, most: usize) -> String {
    super::units(text, most)
}

/// `world_read`: a page of a file from a place in it, its lines numbered, and how to read on.
fn read(app: &mut App, path: &str, from: i32) -> Said {
    on_worlds(app, |w, app| {
        if w.open.is_none() {
            return Err(NO_WORLD.into());
        }
        let text = w.read(path).ok_or_else(|| format!("There is no {path}. world_state lists the files and apps."))?;
        let page = WorldPage::of(&text, from, READ_PAGE);
        let before = text.encode_utf16().take(page.from).filter(|u| *u == u16::from(b'\n')).count();
        let shown = page.text.strip_suffix('\n').unwrap_or(&page.text);
        let numbered: Vec<String> = kotlin::lines(shown)
            .into_iter()
            .enumerate()
            .map(|(n, line)| format!("{:>5}  {line}", before + 1 + n))
            .collect();
        if from == 0 {
            // Never over what the person is writing (B324).
            if !w.edited {
                w.show_file(Some(safe(path).unwrap_or_else(|| path.to_string())));
            }
            let editor = BuiltInApp::Editor.app();
            let name = path.rsplit('/').next().unwrap_or(path).to_string();
            w.arrive_now(app, &editor, &AiDoes::Read(editor.clone(), name));
        }
        let footer = page.footer(path);
        let footer = if footer.is_empty() { footer } else { format!("\n{footer}") };
        let at = if page.from > 0 { format!(" from {}", page.from) } else { String::new() };
        Ok(Answer::ok(numbered.join("\n") + &footer, format!("Read {path}{at}")))
    })
}

// ---- making ----------------------------------------------------------------------------------------------------------

/// Ai at the world's files.
fn at_the_files(w: &mut Worlds, app: &mut App) {
    let files = BuiltInApp::Files.app();
    w.arrive_now(app, &files, &AiDoes::Read(files.clone(), "the files".into()));
}

fn make(app: &mut App, title: Option<&str>, scope: Option<&str>, id: Option<&str>) -> Said {
    on_worlds(app, |w, app| {
        if let Some(id) = id {
            if !w.keep_editor(app) {
                return Err(NOT_KEPT.into());
            }
            if !w.open_world(app, id) {
                return Err(format!("No world {id}. world_state lists them."));
            }
            at_the_files(w, app);
            let open = w.open.clone().unwrap_or_else(|| World::new(id, ""));
            let said = format!("Opened \u{201c}{}\u{201d}.\n{}", open.title, describe(w, app, Some(&open)));
            return Ok(Answer::ok(said, format!("Opened the world \u{201c}{}\u{201d}", open.title)));
        }
        let scope = match scope.filter(|s| !kotlin::is_blank(s)) {
            None => None,
            Some(s) if kotlin::equals_ignore_case(kotlin::trim(s), "open") => {
                app.builder.deck_id.as_ref().map(|deck| format!("{SCOPE_DECK}{deck}"))
            }
            Some(s) if s.starts_with(SCOPE_DECK) || s.starts_with(SCOPE_WEB) => Some(kotlin::trim(s).to_string()),
            Some(_) => return Err("scope is deck:<id>, web:<id> or open.".into()),
        };
        if !w.create(app, title.unwrap_or("World"), scope, AI) {
            return Err(NOT_KEPT.into());
        }
        at_the_files(w, app);
        let (id, title) = w.open.as_ref().map(|w| (w.id.clone(), w.title.clone())).unwrap_or_default();
        Ok(Answer::ok(
            format!(
                "Made and opened \u{201c}{title}\u{201d} ({id}). Write a script with world_write, run it with world_run, or run an instrument with world_tool."
            ),
            format!("Made the world \u{201c}{title}\u{201d}"),
        ))
    })
}

/// What a write came to, said twice over as Kotlin's is.
fn wrote(said: Result<String, String>) -> Answer {
    said.map_or_else(Answer::fail, |said| Answer::ok(said.clone(), said))
}

fn write(app: &mut App, i: &Object) -> Reply {
    let Some(path) = tool_spec::string(i, "path") else { return Answer::fail("world_write needs a path.").into() };
    if tool_spec::bool(i, "delete") == Some(true) {
        return wrote(on_worlds(app, |w, app| w.delete(app, path, AI))).into();
    }
    let begun = on_worlds(app, |w, app| {
        let text = match tool_spec::string(i, "text") {
            Some(text) => text.to_string(),
            None => edited(w, path, &tool_spec::objects(i, "edits"))?,
        };
        w.typed = None;
        w.write(app, path, &text, AI)
    });
    match begun {
        Ok(Written::Typing) => {}
        Ok(Written::Done(said)) => return compiled(app, path, wrote(Ok(said))),
        Err(why) => return Answer::fail(why).into(),
    }
    let path = path.to_string();
    Reply::Waits(Box::new(move |app| {
        if coming(app) {
            return Poll::Pending;
        }
        let done = on_worlds(app, |w, app| {
            // Typed out for whoever watches; with the World not on show, it is written at once.
            if app.page() != PageId::World {
                w.skip(app);
            }
            match w.typed.take() {
                Some(said) => Poll::Ready(wrote(said)),
                None if w.is_typing() => Poll::Pending,
                None => Poll::Ready(Answer::fail(SHUT)),
            }
        });
        done.map(|said| compiled(app, &path, said))
    }))
}

/// Whether a world's `path` is the library of effects'.
fn in_library(path: &str) -> bool {
    safe(path).is_some_and(|p| p.starts_with(MOUNT))
}

/// What was said of a file written, with what its card's effect compiled to when it is one of the library's.
fn compiled(app: &mut App, path: &str, said: Answer) -> Reply {
    let path = safe(path).filter(|_| in_library(path) && !said.is_error);
    let Some(ticket) = path.and_then(|p| app.with(|e: &mut Effects, _| e.written(&p))) else { return said.into() };
    let mut said = Some(said);
    Reply::Waits(Box::new(move |app| {
        let Some(came) = app.with(|e: &mut Effects, _| e.outcome(ticket)) else { return Poll::Pending };
        on_worlds(app, |w, _| w.line(LineKind::Note, came.words.clone()));
        said.take().map_or(Poll::Pending, |said| {
            let words = format!("{}\n{}", said.content, came.words);
            Poll::Ready(Answer { content: words.clone(), summary: words, ..said }.into())
        })
    }))
}

/// A file with some of its words put in the place of others, each found once.
fn edited(w: &mut Worlds, path: &str, edits: &[&Object]) -> Result<String, String> {
    if edits.is_empty() {
        return Err("Give text (the whole file) or edits.".into());
    }
    let there = w.read(path);
    let mut text = there.ok_or_else(|| format!("There is no {path} to edit; write it whole with text."))?;
    for (n, e) in (1..).zip(edits) {
        let find = tool_spec::string(e, "find").unwrap_or_default();
        let replace = tool_spec::string(e, "replace").unwrap_or_default();
        let named = units(find, 80);
        let Some(at) = text.find(find).filter(|_| !find.is_empty()) else {
            return Err(format!("Edit {n}: \u{201c}{named}\u{201d} is not in {path}."));
        };
        // Looked for from its second letter on, so one that overlaps itself is there twice.
        let next = at + find.chars().next().map_or(1, char::len_utf8);
        if text[next..].contains(find) {
            return Err(format!(
                "Edit {n}: \u{201c}{named}\u{201d} appears more than once in {path}; give more of it."
            ));
        }
        text.replace_range(at..at + find.len(), replace);
    }
    Ok(text)
}

// ---- running ---------------------------------------------------------------------------------------------------------

/// What a run comes to, waited for; let go of, it is stopped.
fn waits(run: Option<LetGo>, then: impl FnOnce(crate::world::RunOutcome) -> Answer + 'static) -> Reply {
    let (mut then, mut run) = (Some(then), run);
    Reply::Waits(Box::new(move |app| {
        if coming(app) {
            return Poll::Pending;
        }
        let came = on_worlds(app, |w, _| {
            let ours = run.as_ref().is_some_and(|run| w.runs_still(run));
            if ours { None } else { Some(w.outcome.take()) }
        });
        let Some(came) = came else { return Poll::Pending };
        run = None;
        let said = match (came, then.take()) {
            (Some(Ok(outcome)), Some(then)) => then(outcome),
            (Some(Err(why)), _) => Answer::fail(why),
            _ => Answer::fail(SHUT),
        };
        Poll::Ready(said.into())
    }))
}

fn run(app: &mut App, path: Option<&str>, code: Option<&str>, lang: Option<&str>, seconds: i32) -> Reply {
    let begun = on_worlds(app, |w, app| {
        w.run(app, path, code, lang, seconds, AI)?;
        Ok::<_, String>(w.stopper())
    });
    let what = path.unwrap_or("a snippet").to_string();
    match begun {
        Err(why) => Answer::fail(why).into(),
        Ok(run) => waits(run, move |o| {
            let summary = format!("{} {what}", if o.record.ok { "Ran" } else { "Failed" });
            Answer { is_error: !o.record.ok, outside: o.record.lang == LANG_PY, ..Answer::ok(o.words(WORDS), summary) }
        }),
    }
}

/// `RunOutcome.words`' own limit.
const WORDS: usize = 8_000;

/// An instrument's arguments: an object, or one written out.
fn arguments(raw: Option<&Element>) -> Result<Object, String> {
    match raw {
        None | Some(Element::Null) => Ok(Object::default()),
        Some(Element::Object(o)) => Ok(o.clone()),
        Some(Element::Array(_)) => Err("args is an object.".into()),
        Some(primitive) => match json::parse(primitive.content().unwrap_or_default()) {
            Ok(Element::Object(o)) => Ok(o),
            _ => Err("args is an object, like {\"conditions\": [\"Starters>=1\"]}.".into()),
        },
    }
}

/// `Instruments.claims`' own most.
const CLAIMS: usize = 24;

fn claims_of(answer: &Element) -> String {
    let claims = instruments::claims(answer, CLAIMS);
    if claims.is_empty() {
        return String::new();
    }
    let each: Vec<String> = claims.iter().map(|c| format!("- {c}")).collect();
    format!("\nClaims:\n{}", each.join("\n"))
}

/// An instrument run with no World: nothing pinned, its numbers as claims.
fn alone(app: &mut App, name: &str, args: Object, note: &'static str) -> Reply {
    let host = on_worlds(app, Worlds::host_now);
    let (study, done) = (name.to_string(), format!("Ran the {name} instrument"));
    let ran = move |_: &crate::work::Asked| {
        let r = instruments::run(&study, &args, host.as_ref())?;
        Ok(format!("{}{note}{}", r.lines.join("\n"), claims_of(&r.answer)))
    };
    away(app, "an instrument", ran, move |_, said: Result<String, String>| {
        said.map_or_else(Answer::fail, |said| Answer::ok(said, done)).into()
    })
}

fn tool(app: &mut App, name: &str, raw: Option<&Element>) -> Reply {
    if name == "list" {
        return Answer::ok(instruments::list(), "Listed the instruments").into();
    }
    let args = match arguments(raw) {
        Ok(args) => args,
        Err(why) => return Answer::fail(why).into(),
    };
    if on_worlds(app, |w, _| w.open.is_none()) {
        return alone(app, name, args, "\nNo world is open, so nothing was pinned.");
    }
    let begun = on_worlds(app, |w, app| {
        w.tool(app, name, &args, AI)?;
        Ok::<_, String>(w.stopper())
    });
    let done = format!("Ran the {name} instrument");
    match begun {
        Err(why) => Answer::fail(why).into(),
        Ok(run) => waits(run, move |o| {
            // With its value among them already, cut shorter.
            let value = o.value.as_ref().map(|v| format!("\nAnswer: {v}")).unwrap_or_default();
            Answer::ok(o.words(WORDS) + &value, done)
        }),
    }
}

/// `run_instrument`.
fn instrument(app: &mut App, name: Option<&str>, raw: Option<&Element>) -> Reply {
    let Some(name) = name else { return Answer::fail("Name the instrument.").into() };
    if name == "list" {
        return Answer::ok(instruments::list(), "Listed the instruments").into();
    }
    match arguments(raw) {
        Ok(args) => alone(app, name, args, ""),
        Err(why) => Answer::fail(why).into(),
    }
}

// ---- showing ---------------------------------------------------------------------------------------------------------

fn show(app: &mut App, i: &Object) -> Said {
    let string = |key: &str| tool_spec::string(i, key);
    if string("action") == Some("remove") {
        let id = string("id").ok_or("remove needs the board's id.")?;
        return on_worlds(app, |w, app| w.remove_board(app, id, AI)).map(|said| Answer::ok(said.clone(), said));
    }
    let kind = string("kind").ok_or("put needs a kind.")?;
    let payload = match i.get("body") {
        None | Some(Element::Null) => return Err("put needs a body.".into()),
        Some(body @ (Element::Object(_) | Element::Array(_))) => json::to_text(body),
        Some(primitive) => primitive.content().unwrap_or_default().to_string(),
    };
    let tab = tool_spec::bool(i, "open") != Some(false);
    let shown = Shown {
        id: string("id").map(String::from),
        title: string("title").unwrap_or_default().to_string(),
        // Its own word for it is read with its body.
        kind: BoardKind::Markdown,
        payload,
        note: string("note").unwrap_or_default().to_string(),
    };
    let b = on_worlds(app, |w, app| w.put_board(app, &shown, kind, AI, tab))?;
    let at = WorldAddress::Board(b.id.clone()).format();
    let after = if tab { ", open in a Browser tab." } else { "; not opened (world_open shows it)." };
    Ok(Answer::ok(
        format!("Pinned {}: \u{201c}{}\u{201d} at {at}{after}", b.id, b.title),
        format!("Pinned \u{201c}{}\u{201d}", b.title),
    ))
}

/// `world_open`: what the person asked to see, brought up as the desktop's focus rules let it.
fn open(app: &mut App, raw: &str) -> Said {
    let word = kotlin::trim(raw);
    if word.is_empty() {
        return Err("world_open needs an address, a file's path, or an app's name.".into());
    }
    let named =
        |a: &BuiltInApp| kotlin::equals_ignore_case(a.id(), word) || kotlin::equals_ignore_case(a.title(), word);
    on_worlds(app, |w, app| {
        if let Some(own) = BuiltInApp::ENTRIES.into_iter().find(named) {
            let title = own.title();
            w.arrive(app, own, &AiDoes::Read(own.app(), title.into()));
            return Ok(Answer::ok(format!("Opened {title}."), format!("Opened {title}")));
        }
        let scheme = word.get(..world_address::SCHEME.len());
        if scheme.is_some_and(|s| kotlin::equals_ignore_case(s, world_address::SCHEME)) {
            return page(w, app, &world_address::parse(word));
        }
        let path = safe(word).ok_or_else(|| {
            format!(
                "\u{201c}{word}\u{201d} is not an address (world://\u{2026}), a file of the world, or an app's name."
            )
        })?;
        if w.read(&path).is_none() {
            return Err(format!("There is no {path}. world_state lists the files."));
        }
        // Another file under the person's keys would take their next letters.
        if w.edited {
            let theirs = w.editor_path.as_deref().unwrap_or("null");
            let said =
                format!("The Editor stays on {theirs}, which the person is writing; {path} was not opened over it.");
            return Ok(Answer::ok(said, "Left the Editor to you"));
        }
        w.show_file(Some(path.clone()));
        w.arrive(app, BuiltInApp::Editor, &AiDoes::Read(BuiltInApp::Editor.app(), path.clone()));
        Ok(Answer::ok(format!("Opened {path} in the Editor."), format!("Opened {path}")))
    })
}

fn page(w: &mut Worlds, app: &mut App, address: &WorldAddress) -> Said {
    match address {
        WorldAddress::Unknown(raw, why) => {
            Err(format!("\u{201c}{raw}\u{201d} is no page: {why}. world://home lists every page."))
        }
        WorldAddress::App(slug) => {
            let made = w.desk.apps.iter().find(|m| m.slug == *slug).map(AppManifest::title);
            let title =
                made.ok_or_else(|| format!("There is no app \u{201c}{slug}\u{201d}. world_state lists the apps."))?;
            w.arrive_at(app, &AppRef::Made(slug.clone()), &AiDoes::OpenApp(slug.clone(), title.clone()));
            Ok(Answer::ok(format!("Opened the app {slug}."), format!("Opened {title}")))
        }
        page => {
            if w.open.is_none() {
                return Err("No world is open.".into());
            }
            let text = page.format();
            // `WorldBrowser.go(raw, by)`: the tab on it already, else the one in view, else a new one.
            let tabs = &w.desk.desk.tabs;
            let next = match (tabs.showing(&text), tabs.current()) {
                (Some(there), _) => tabs.select(&there.id),
                (None, Some(tab)) => tabs.go(&tab.id, &text),
                (None, None) => tabs
                    .open(&text, &Opening { at: w.now(), by: AI, turn: w.desk.desk.turn, select: true, group: None }),
            };
            w.desk.apply(&DeskOp::Tabs(next));
            let tab = w.desk.desk.tabs.selected.clone().unwrap_or_default();
            w.arrive(app, BuiltInApp::Browser, &AiDoes::Show(tab, None));
            Ok(Answer::ok(format!("Opened {text} in the Browser."), format!("Opened {text}")))
        }
    }
}
