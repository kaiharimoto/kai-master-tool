//! Present, Ai's hands (`AiPresent.kt`): the outline of a presentation, a batch of edits to it, and a look at one slide, on what
//! the editor reads, so an edit Ai makes is on the canvas at once and one step of the person's Undo.
//!
//! The edits themselves are [`present_writer`]'s; what needs the rest of the app is here: a new profile of a saved deck, a module
//! made of the deck's siding, practice or an event.

use std::fmt::Write as _;
use std::sync::Arc;
use std::task::Poll;
use std::time::{Duration, Instant};

use neue_core::ai::card_words::{self, Resolved};
use neue_core::ai::chat::Image;
use neue_core::ai::providers::providers::{self, Wire};
use neue_core::ai::tool_spec;
use neue_core::ai::vision::sight::{self, Sight};
use neue_core::ai::web::one_line;
use neue_core::json::{Element, Object, to_text};
use neue_core::kotlin::{self, random::Random};
use neue_core::kotlinx::Map;
use neue_core::model::card::CardId;
use neue_core::present::ai::present_report;
use neue_core::present::ai::present_writer::{self, Context, Refusal};
use neue_core::present::edit::present_edits::{self, Beginning};
use neue_core::present::modules::{self, ModuleInput, Pick, Refreshed, Shoutout};
use neue_core::present::present_model::{DeckSnapshot, Presentation, start_theme, style_name};
use neue_core::present::profile_plan::{OFF, ProfilePlan, Unread, ZONES, picture_cards, picture_names, zone_name};
use neue_core::present::stage::webcam_layout::WebcamZone;
use neue_core::present::{Thrown, profile_reasons, profile_review, slide_layouts, themes};
use neue_core::stored::generated::{NeueTheme, PresentPrefs};
use neue_core::ydk::deck_exports::base64;
use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::tokens::{Look, tokens};
use skia_safe::{EncodedImageFormat, Picture, surfaces};

use super::learn::away;
use super::{Answer, Desk, Group, Reply};
use crate::ai::pictures;
use crate::ai::queue::Attached;
use crate::library::now;
use crate::pages::present;
use crate::present::holder::Presentations;
use crate::present::module_data;
use crate::present::out::Kind;
use crate::present::service::{self, Profile};
use crate::present::stand::{self, Cards, Place};
use crate::shell::{App, PageId};
use crate::work::Work;

/// How large a slide is drawn for Ai to look at.
const SEEN: (i32, i32) = (960, 540);
/// How long it waits for its pictures (`PresentOutput.picture`).
const PATIENCE: Duration = Duration::from_secs(20);
/// Why what is asked for cannot be done now.
const BUSY: &str = "Wait until the running presentation, import or export finishes before editing.";

/// Present's tools.
pub(super) struct PresentTools;

impl Group for PresentTools {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        Some(match name {
            "present_state" => state(desk.app, i).unwrap_or_else(|why| Answer::fail(why).into()),
            "present_edit" => {
                let mut ops: Vec<Object> = tool_spec::objects(i, "ops").into_iter().cloned().collect();
                // One that names no deck is of the deck that is open, and a swarm's of its own.
                if let Some(own) = desk.caller.own_deck() {
                    let begins = |op: &&mut Object| tool_spec::string(op, "action") == Some("create");
                    for op in ops.iter_mut().filter(begins).filter(|op| tool_spec::string(op, "deck_id").is_none()) {
                        op.put("deck_id", Element::string(own.as_str()));
                    }
                }
                edit(desk.app, ops)
            }
            "present_view" => view(desk, i.get("slide")).unwrap_or_else(|why| Answer::fail(why).into()),
            _ => return None,
        })
    }
}

fn card_name(app: &App, id: i32) -> Option<String> {
    app.builder.cards.by_id(CardId(id)).map(|card| card.name.clone())
}

fn card_id(app: &App, word: &str) -> Option<i32> {
    match card_words::resolve(word, &app.builder.cards) {
        Resolved::Found { card, .. } => Some(card.id.0),
        Resolved::Unknown { .. } => None,
    }
}

/// A primitive's text; none for null, a list or an object.
fn content(e: Option<&Element>) -> Option<&str> {
    match e? {
        Element::Primitive { content, .. } => Some(content),
        _ => None,
    }
}

fn open(app: &App) -> Option<Arc<Presentation>> {
    app.held::<Presentations>()?.open().cloned()
}

/// Which slide `word` is, by its id or its number.
fn slide_at(p: &Presentation, word: &str) -> Option<usize> {
    let numbered = || usize::try_from(kotlin::to_int_or_null(word)?).ok()?.checked_sub(1);
    p.index_of(word).or_else(numbered).filter(|i| *i < p.slides.len())
}

// ---- what there is -------------------------------------------------------------------------------------------------

fn state(app: &mut App, i: &Object) -> Result<Reply, String> {
    let id = tool_spec::string(i, "presentation_id");
    let mode = tool_spec::string(i, "mode").unwrap_or("outline");
    if mode == "sources" {
        let deck = tool_spec::string(i, "deck_id").map(String::from).or_else(|| app.builder.deck_id.clone());
        return sources(app, &deck.ok_or("Choose a saved deck_id.")?).map(Reply::from);
    }
    app.with(|present: &mut Presentations, _| present.ensure_loaded());
    let present = app.held::<Presentations>().ok_or("Present is not here.")?;
    let p = match id {
        Some(id) => {
            let found = present.library.iter().find(|p| p.id == id).cloned();
            Some(found.ok_or_else(|| format!("No presentation {id}."))?)
        }
        None => present.open().cloned(),
    };
    let Some(p) = p else { return Ok(listed(&present.library).into()) };
    if mode == "check" {
        return Ok(checked(app, p));
    }
    if open(app).is_none_or(|open| open.id != p.id) {
        app.with(|present: &mut Presentations, _| present.open_it(&p));
        app.go(PageId::Present, None);
    }
    let all = i32::try_from(p.slides.len()).unwrap_or(i32::MAX);
    let start = tool_spec::int(i, "start").unwrap_or(1);
    let count = tool_spec::int(i, "count").unwrap_or(all);
    if start < 1 || start > all.max(1) || count < 0 {
        return Err("Choose a slide in this presentation.".into());
    }
    let said = present_report::outline_of(&p, &|id| card_name(app, id), start, count);
    Ok(Answer::ok(kotlin::trim(&said), format!("Read \u{201c}{}\u{201d}", p.name)).into())
}

fn listed(all: &[Arc<Presentation>]) -> Answer {
    if all.is_empty() {
        let said = "No presentations yet. Make a deck profile with present_edit's create.";
        return Answer::ok(said, "Present: none yet");
    }
    let line = |p: &Arc<Presentation>| {
        let deck = p.deck.as_ref().map(|deck| format!(" | deck {}", one_line::joined(&deck.name))).unwrap_or_default();
        format!("- {} | {} | {} | {} slides{deck}", p.id, p.name, style_name(&p.style), p.slides.len())
    };
    let lines: Vec<String> = all.iter().map(line).collect();
    let said = "None is open. Presentations (open one with present_state's id, then edit it):";
    Answer::ok(format!("{said}\n{}", lines.join("\n")), format!("Listed {} presentations", all.len()))
}

/// What an outline is written from: the list's print and the guide's, with the cards and the chapters by their ids.
fn sources(app: &App, id: &str) -> Result<Answer, String> {
    let live = service::live_deck(app, id).ok_or_else(|| format!("No saved deck {id}."))?;
    let said = live.read(|data| {
        let mut out = format!(
            "Use this deckId and listStamp for neue-profile/1. Read the guide before writing any claims.\ndeckId {id}    listStamp {}\n",
            data.list_stamp
        );
        for zone in ZONES {
            let _ = writeln!(out, "{} ({zone})", zone_name(zone));
            let cards = data.deck.section(zone);
            for (n, card) in cards.iter().enumerate().filter(|(n, card)| !cards[..*n].contains(card)) {
                let group = data.deck.group_of(*card).and_then(|group| data.deck.group(group));
                let group = group.filter(|_| zone == DeckSnapshot::SECTION_MAIN).map_or_else(String::new, |group| one_line::joined(&group.name));
                let copies = cards[n..].iter().filter(|it| *it == card).count();
                let name = data.card(*card).map_or("missing print", |card| &card.name);
                let said = format!("  {card}   {copies} \u{d7} {name}   {group}");
                let _ = writeln!(out, "{}", kotlin::trim_end(&said));
            }
        }
        for chapter in data.book.iter().flat_map(|book| &book.chapters) {
            let stamp = data.stamps.0.iter().find(|(id, _)| *id == chapter.id).map_or("null", |(_, stamp)| stamp);
            let _ = writeln!(out, "{}    {stamp}    {}", chapter.id, one_line::joined(&chapter.title));
            for section in &chapter.sections {
                let _ = writeln!(out, "    {}    {}", section.id, section.title);
            }
        }
        out
    })?;
    Ok(Answer::ok(said, "Read profile sources"))
}

fn checked(app: &mut App, p: Arc<Presentation>) -> Reply {
    let live = service::live(app, &p);
    let files = app.with(|present: &mut Presentations, _| present.files().clone());
    away(
        app,
        "present: check",
        move |_| {
            let missing: Vec<String> = picture_names(&p).into_iter().filter(|name| !files.intact(name)).collect();
            let here = |name: &str| !missing.iter().any(|it| it == name);
            let findings = match &live {
                Some(live) => live.read(|data| profile_review::check(&p, Some(data), false, &here))?,
                None => profile_review::check(&p, None, false, &here),
            };
            let shown = p.slides.iter().filter(|slide| !slide.hidden).count();
            let (prints, all) = (p.card_media.0.len(), picture_cards(&p).len());
            let mut out = format!("{shown} visible. {prints}/{all} prints attached.\n");
            if live.is_none() {
                out += "Saved list unavailable. Snapshot checks only.\n";
            }
            let mut asks =
                profile_reasons::choices(&p).into_iter().filter(profile_reasons::Choice::unanswered).peekable();
            if asks.peek().is_some() {
                out += "Ask the player for missing reasons. Set edit_slide slots.body for the audience and notes for the speaker.\n";
            }
            for ask in asks {
                let _ = writeln!(out, "Slide {}    {}    {}", ask.index + 1, ask.label(), ask.question());
            }
            if findings.is_empty() {
                out += "No automatic issues found. Verify strategic claims separately.\n";
            }
            for found in findings {
                let slide = found.slide.map(|i| format!("Slide {}. ", i + 1)).unwrap_or_default();
                let _ = writeln!(out, "{slide}{}", found.message);
            }
            Ok(Answer::ok(out, format!("Checked {}", p.name)))
        },
        |_, said: Result<Answer, String>| said.into(),
    )
}

// ---- edits ---------------------------------------------------------------------------------------------------------

/// The operations in order: the writer's in runs, the app's own between them, the whole batch one Undo.
#[derive(Default)]
struct Batch {
    ops: Vec<Object>,
    /// The next to do.
    at: usize,
    /// The writer's, waiting for one that is not.
    run: Vec<Object>,
    lines: Vec<String>,
    p: Option<Presentation>,
    touched: Option<String>,
    failed: bool,
}

/// Why an operation of the app's own cannot be done.
enum Wrong {
    /// Said to Ai, and the rest is left.
    Said(String),
    /// What Kotlin does not catch: the whole call fails, and nothing of it is kept.
    Broke(Thrown),
}

impl From<String> for Wrong {
    fn from(why: String) -> Self {
        Wrong::Said(why)
    }
}

impl From<Thrown> for Wrong {
    fn from(thrown: Thrown) -> Self {
        Wrong::Broke(thrown)
    }
}

/// `e.message ?: e::class.simpleName`, as the host says what a tool threw.
fn broke(thrown: &Thrown) -> Reply {
    Reply::Threw(match thrown {
        Thrown::Serialization(why) => why.clone(),
        other => other.name().to_string(),
    })
}

/// Whether a talk is shown, written out or brought in.
fn busy(app: &mut App) -> bool {
    let at_work = app.with(|present: &mut Presentations, _| present.job.is_some() || present.playing.is_some());
    at_work || present::exporting(app)
}

fn edit(app: &mut App, ops: Vec<Object>) -> Reply {
    if ops.is_empty() {
        return Answer::fail("Give ops.").into();
    }
    if busy(app) {
        return Answer::fail(BUSY).into();
    }
    let p = app.with(|present: &mut Presentations, _| {
        present.ensure_loaded();
        present.open().map(|open| (**open).clone())
    });
    Batch { ops, p, ..Batch::default() }.goes_on(app)
}

impl Batch {
    fn stop(&mut self, why: &str) {
        self.lines.push(format!("{}. {why}", self.lines.len() + 1));
        self.failed = true;
    }

    /// The writer's own operations that wait, done.
    fn flush(&mut self, app: &mut App) -> Result<(), Thrown> {
        if self.run.is_empty() || self.failed {
            return Ok(());
        }
        let Some(start) = &self.p else {
            let why = "There is no presentation open: begin with create, or open one with present_state.";
            self.lines.push(why.to_string());
            self.failed = true;
            return Ok(());
        };
        let run = &self.run;
        let written = app.with(|present: &mut Presentations, app| {
            let mut context = Context { card: &|word| card_id(app, word), random: present.random() };
            present_writer::apply(start, run, &mut context)
        })?;
        let base = self.lines.len();
        self.lines.extend(written.lines.iter().map(|line| renumbered(line, base)));
        self.p = Some(written.presentation);
        self.touched = written.touched.or(self.touched.take());
        self.failed |= !written.ok;
        self.run.clear();
        Ok(())
    }

    fn goes_on(mut self, app: &mut App) -> Reply {
        while !self.failed && self.at < self.ops.len() {
            let op = self.ops[self.at].clone();
            self.at += 1;
            let action = tool_spec::string(&op, "action").unwrap_or_default();
            if present_writer::ACTIONS.contains(&action) {
                self.run.push(op);
                continue;
            }
            if let Err(thrown) = self.flush(app) {
                return broke(&thrown);
            }
            if self.failed {
                break;
            }
            let done = match action {
                "" => Err(Wrong::Said("An op has no action.".into())),
                "create" => {
                    // What was edited before stays, as a step of its own; and nothing of it is left to put over what the person
                    // does while the new one is made.
                    self.commit(app);
                    self.p = None;
                    match create(app, &op) {
                        Ok(Making::Now(made)) => {
                            self.made(app, *made);
                            Ok(())
                        }
                        Ok(Making::Away(work, begun)) => return self.waits(app, work, begun),
                        Err(why) => Err(Wrong::Said(why)),
                    }
                }
                "add_module" => self.add_module(app, &op),
                "refresh_module" => self.refresh(app, &op),
                other => Err(Wrong::Said(format!("Unknown action {other}."))),
            };
            match done {
                Ok(()) => {}
                Err(Wrong::Said(why)) => self.stop(&why),
                Err(Wrong::Broke(thrown)) => return broke(&thrown),
            }
        }
        if let Err(thrown) = self.flush(app) {
            return broke(&thrown);
        }
        self.over(app).into()
    }

    /// A profile being made away from the window, and the rest of the batch once it is.
    fn waits(mut self, app: &App, work: Task, begun: Option<Begun>) -> Reply {
        away(
            app,
            "present: profile",
            move |_| work(),
            move |app, made| {
                // Nothing is opened over a show begun meanwhile.
                match made.and_then(|made| if busy(app) { Err(BUSY.into()) } else { Ok(made) }) {
                    Ok(made) => {
                        if let Some(begun) = begun {
                            begun.kept(app, &made.id);
                        }
                        self.made(app, made);
                    }
                    Err(why) => self.stop(&unmade(&why)),
                }
                self.goes_on(app)
            },
        )
    }

    fn made(&mut self, app: &mut App, made: Presentation) {
        let (id, style, slides) = (&made.id, style_name(&made.style), made.slides.len());
        let line = format!("Made \u{201c}{}\u{201d} (id {id}), {style}, {slides} slides", made.name);
        self.lines.push(format!("{}. {line}", self.lines.len() + 1));
        app.with(|present: &mut Presentations, _| present.create(made.clone()));
        app.go(PageId::Present, None);
        self.p = Some(made);
    }

    /// What was made of the one open, kept as one step of Undo.
    fn commit(&self, app: &mut App) {
        let Some(next) = &self.p else { return };
        let mut what: Vec<String> = Vec::new();
        for action in self.ops.iter().filter_map(|op| tool_spec::string(op, "action")) {
            let action = action.replace('_', " ");
            if !what.contains(&action) {
                what.push(action);
            }
        }
        let label = format!("Ai: {}", what.join(", "));
        app.with(|present: &mut Presentations, _| {
            if present.open().is_some_and(|open| open.id == next.id) {
                present.commit(next.clone(), &label, None);
                present.seal();
            }
        });
    }

    fn over(self, app: &mut App) -> Answer {
        self.commit(app);
        let touched = self.touched.as_deref();
        app.with(|present: &mut Presentations, _| {
            if touched.is_some_and(|id| present.open().is_some_and(|open| open.slide(id).is_some())) {
                present.turn_to(touched);
                present.selection.clear();
            }
        });
        let mut said = self.lines.join("\n") + "\n";
        if self.failed {
            said += "Stopped there; the ops before it are done. Fix that one and send the rest again.\n";
        }
        if let Some(open) = open(app) {
            if let Some(at) = touched.and_then(|id| open.index_of(id)) {
                let _ = writeln!(said, "Check it with present_view {{slide: {}}}.", at + 1);
            }
            let _ = write!(said, "\u{201c}{}\u{201d}: {} slides.", open.name, open.slides.len());
        }
        let count = self.ops.len();
        let summary = if self.failed {
            "Present: stopped at an edit".to_string()
        } else {
            format!("Edited the presentation ({count} {})", if count == 1 { "change" } else { "changes" })
        };
        let is_error = self.failed && self.lines.len() <= 1;
        Answer { is_error, ..Answer::ok(kotlin::trim(&said), summary) }
    }

    /// A module's slides, made of the app's data and what Ai gave, after the slide it names.
    fn add_module(&mut self, app: &mut App, op: &Object) -> Result<(), Wrong> {
        let Some(p) = self.p.clone() else {
            self.lines.push("There is no presentation open.".into());
            self.failed = true;
            return Ok(());
        };
        let word = tool_spec::string(op, "type").map(|word| word.replace(' ', "_"));
        let kind = word.and_then(|word| modules::ALL.into_iter().find(|it| kotlin::equals_ignore_case(it, &word)));
        let Some(kind) = kind else {
            return Err(Wrong::Said(format!("add_module: give type, one of {}", modules::ALL.join(", "))));
        };
        let input = given(app, op, kind)?;
        let thanked = kind == modules::SHOUTOUTS && !input.shoutouts.is_empty();
        let gathered = module_data::gather(app, &p, kind, input);
        if kind == modules::SIDING && gathered.matchups.is_empty() {
            let why = "the deck has no siding plans (or none by those names). Make them with set_siding_plan first.";
            return Err(Wrong::Said(format!("add_module siding: {why}")));
        }
        if kind == modules::MATCHUPS && gathered.rows.is_empty() {
            let why = "no practice games are logged for this deck. Log them with log_game first.";
            return Err(Wrong::Said(format!("add_module matchups: {why}")));
        }
        if let Some(why) = modules::missing(kind, &gathered) {
            return Err(Wrong::Said(format!("add_module {}: {why}", kotlin::lowercase(kind))));
        }
        let made =
            app.with(|present: &mut Presentations, _| modules::generate(kind, &gathered, now(), present.random()))?;
        let last = i32::try_from(p.slides.len()).unwrap_or(i32::MAX) - 1;
        let ends = p.slides.last().is_some_and(|slide| slide.layout == slide_layouts::END_CARD);
        let named = tool_spec::string(op, "after").and_then(|word| {
            let at = p.index_of(word).and_then(|at| i32::try_from(at).ok());
            at.or_else(|| kotlin::to_int_or_null(word).map(|n| n.wrapping_sub(1)))
        });
        let mut after = named.unwrap_or(last - i32::from(ends));
        let ids: Vec<String> = made.iter().map(|slide| slide.id.clone()).collect();
        let mut next = p;
        for slide in made {
            next = present_edits::add_slide(next, slide, Some(after));
            after = after.wrapping_add(1);
        }
        self.p = Some(next);
        let (count, slides) = (ids.len(), if ids.len() == 1 { "slide" } else { "slides" });
        let logos = if thanked { " Their logos are empty picture slots: the person adds them." } else { "" };
        let name = kotlin::lowercase(modules::name(kind));
        let line = format!("Added {name}: {count} {slides} ({}).{logos}", ids.join(", "));
        self.lines.push(format!("{}. {line}", self.lines.len() + 1));
        self.touched = ids.into_iter().next().or(self.touched.take());
        Ok(())
    }

    fn refresh(&mut self, app: &mut App, op: &Object) -> Result<(), Wrong> {
        let Some(p) = self.p.clone() else {
            self.lines.push("There is no presentation open.".into());
            self.failed = true;
            return Ok(());
        };
        let word = tool_spec::string(op, "slide");
        let Some(at) = word.and_then(|word| slide_at(&p, word)) else {
            return Err(Wrong::Said(format!("refresh_module: no slide {}", word.unwrap_or("null"))));
        };
        let slide = &p.slides[at];
        // The first of its id, which is the one that is changed.
        let n = p.index_of(&slide.id).unwrap_or(at) + 1;
        if slide.module.is_none() {
            return Err(Wrong::Said(format!("refresh_module: slide {n} is not a module's")));
        }
        // Ids of its own: drawn on from where the holder's stand, the next element made here would be called what one of these is.
        let mut random = app.with(|present: &mut Presentations, _| Random::new(present.random().next_long()));
        match module_data::refreshed(app, &p, slide, &mut random) {
            Refreshed::Made(fresh) => {
                let id = slide.id.clone();
                self.p = Some(present_edits::update_slide(p, &id, |_| (*fresh).clone()));
                self.touched = Some(id);
                let line = format!("Refreshed slide {n} from its data; what was changed by hand stayed");
                self.lines.push(format!("{}. {line}", self.lines.len() + 1));
                Ok(())
            }
            Refreshed::Gone(why) => Err(Wrong::Said(format!("refresh_module: slide {n} was left as it was. {why}"))),
        }
    }
}

/// One of the writer's lines, numbered from 1 for its own run, numbered in the batch: `n. …`, or `Operation n …`.
fn renumbered(line: &str, base: usize) -> String {
    let (before, rest) = line.strip_prefix("Operation ").map_or(("", line), |rest| ("Operation ", rest));
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    match rest[..digits].parse::<usize>() {
        Ok(n) => format!("{before}{}{}", n + base, &rest[digits..]),
        Err(_) => line.to_string(),
    }
}

/// What a module is made of, as Ai gave it.
fn given(app: &mut App, op: &Object, kind: &str) -> Result<ModuleInput, String> {
    let mut unknown = Vec::new();
    let list = |key: &str| match op.get(key) {
        Some(Element::Array(items)) => items.clone(),
        _ => Vec::new(),
    };
    let mut picks = |key: &str| {
        let mut out = Vec::new();
        for e in list(key) {
            let of = e.as_object();
            // A card that is null, a word all the same to Kotlin, is no card.
            let named =
                of.and_then(|of| of.get("card")).filter(|c| matches!(c, Element::Primitive { .. } | Element::Null));
            let Some(word) = content(named.or(Some(&e))) else { continue };
            match card_id(app, word) {
                Some(id) => {
                    let note = content(of.and_then(|of| of.get("note"))).unwrap_or_default();
                    out.push(Pick { note: note.to_string(), ..Pick::new(id) });
                }
                None => unknown.push(format!("\u{201c}{word}\u{201d}")),
            }
        }
        out
    };
    let (strong, weak, picks) = (picks("strong"), picks("weak"), picks("picks"));
    if !unknown.is_empty() {
        let unknown = unknown.join(", ");
        let why = "nothing added. Check the names with search_cards.";
        return Err(format!("add_module: no card called {unknown}; {why}"));
    }
    let thanks = |e: &Element| {
        let of = e.as_object()?;
        let word = |key: &str| content(of.get(key)).unwrap_or_default().to_string();
        Some(Shoutout { name: word("name"), handle: word("handle"), line: word("line"), ..Shoutout::new() })
    };
    let said = |key: &str| tool_spec::string(op, key).unwrap_or_default().to_string();
    let params = match kind {
        modules::SIDING => {
            let names: Vec<String> =
                list("matchups").iter().filter_map(|e| content(Some(e)).map(String::from)).collect();
            vec![("matchups".to_string(), names.join("\n"))]
        }
        modules::TOURNAMENT => {
            let event = tool_spec::string(op, "event_id").map(String::from);
            let event = event.or_else(|| {
                let doc = module_data::document(app);
                module_data::events(&doc).first().map(|event| event.id.clone())
            });
            let none =
                "add_module tournament: there are no events on Prep; make one with set_event and log its rounds first.";
            vec![("event".to_string(), event.ok_or(none)?)]
        }
        _ => Vec::new(),
    };
    Ok(ModuleInput {
        title: said("title"),
        strong,
        weak,
        picks,
        placement: said("placement"),
        shoutouts: list("shoutouts").iter().filter_map(thanks).collect(),
        params: Map(params),
        ..ModuleInput::new()
    })
}

// ---- a new one -----------------------------------------------------------------------------------------------------

/// A presentation made for a thread to make.
type Task = Box<dyn FnOnce() -> Result<Presentation, String> + Send>;

enum Making {
    /// It is made.
    Now(Box<Presentation>),
    /// It is made away from the window, and then these are the settings a new one begins with.
    Away(Task, Option<Begun>),
}

/// Why no profile was made, from an outline or from the list and the guide.
fn unmade(why: &str) -> String {
    format!("Profile unchanged. {why}")
}

/// What a new one is begun with from here on, once it is made.
struct Begun {
    style: String,
    webcam: bool,
    webcam_preset: String,
    creator: String,
}

impl Begun {
    /// Put over the settings as they stand by then, the rest of them left alone.
    fn kept(self, app: &mut App, id: &str) {
        let Begun { style, webcam, webcam_preset, creator } = self;
        let open = Some(id.to_string());
        app.update_settings(|s| {
            s.present = PresentPrefs { style, webcam, webcam_preset, creator, open, ..s.present.clone() };
        });
    }
}

/// An outline of Ai's, read and held to the deck it is of.
fn planned(app: &mut App, plan: &Element, deck: Option<&str>) -> Result<Task, String> {
    let plan = ProfilePlan::read(&to_text(plan)).map_err(|why| match why {
        Unread::Json(why) => why.to_string(),
        Unread::Refused(why) => why,
    })?;
    if deck.is_some_and(|deck| deck != plan.deck_id) {
        return Err("The requested deck and the profile deck differ.".into());
    }
    plan.require_evidence()?;
    let source = service::saved(app, &plan.deck_id).ok_or_else(|| format!("No saved deck {}.", plan.deck_id))?;
    let deck = source.snapshot(app);
    let work = app.with(|present: &mut Presentations, app| service::compiling(app, present, plan, deck));
    Ok(Box::new(work))
}

fn create(app: &mut App, op: &Object) -> Result<Making, String> {
    let deck_id = tool_spec::string(op, "deck_id");
    if let Some(plan) = op.get("profile_plan") {
        let work = planned(app, plan, deck_id).map_err(|why| unmade(&why))?;
        return Ok(Making::Away(work, None));
    }
    let snapshot = if let Some(id) = deck_id {
        let gone = || format!("create: no saved deck {id}; list_decks has their ids");
        Some(service::saved(app, id).ok_or_else(gone)?.snapshot(app))
    } else {
        let deck = &app.builder.deck;
        let empty = deck.main.is_empty() && deck.extra.is_empty();
        (!empty).then(|| service::Source { name: app.builder.named(), ..service::Source::builder(app) }.snapshot(app))
    };
    let settings = app.settings();
    let (prefs, dark) = (settings.present.clone(), settings.theme == NeueTheme::Ink);
    let style = tool_spec::string(op, "style").and_then(present_writer::style_of).map(String::from);
    let style = style.unwrap_or_else(|| prefs.style.clone());
    let theme = tool_spec::string(op, "theme").and_then(themes::named).map(|theme| theme.id.clone());
    let theme = theme.unwrap_or_else(|| start_theme(&prefs, dark).to_string());
    let zone = WebcamZone { enabled: prefs.webcam, preset: prefs.webcam_preset.clone(), ..WebcamZone::new() };
    let webcam = match tool_spec::obj(op, "webcam") {
        None => zone,
        Some(of) => present_writer::webcam_of(zone, of).map_err(|why| match why {
            Refusal::Problem(why) => format!("create: {why}"),
            Refusal::Thrown(thrown) => format!("create: {}", thrown.name()),
        })?,
    };
    let creator = tool_spec::string(op, "creator").map_or_else(|| prefs.creator.clone(), String::from);
    let named = || snapshot.as_ref().map(|deck| format!("{} deck profile", one_line::joined(&deck.name)));
    let name = tool_spec::string(op, "name").map(String::from).or_else(named);
    let name = name.unwrap_or_else(|| "Untitled presentation".into());
    let begun = Begun {
        style: style.clone(),
        webcam: webcam.enabled,
        webcam_preset: webcam.preset.clone(),
        creator: creator.clone(),
    };
    if tool_spec::bool(op, "guide_profile") == Some(true) {
        let deck = snapshot.ok_or("Choose a saved deck or load one in the builder.")?;
        let guide = service::book(app, deck.deck_id.as_deref());
        let asked = Profile {
            name,
            creator,
            theme,
            camera: if webcam.enabled { webcam.preset } else { OFF.into() },
            individual: tool_spec::bool(op, "card_details").unwrap_or(true),
            chapters: tool_spec::strings(op, "guide_chapters"),
        };
        let work = app.with(|present: &mut Presentations, app| service::building(app, present, deck, guide, asked));
        return Ok(Making::Away(Box::new(work), Some(begun)));
    }
    let made = app.with(|present: &mut Presentations, _| {
        let (id, now) = (present.new_id(), now());
        if snapshot.is_some() {
            let from = Beginning { id, name, deck: snapshot, style, theme, webcam, creator, now };
            return present_edits::new_profile(from, present.random());
        }
        let slides = vec![slide_layouts::slide(slide_layouts::TITLE, present.random())];
        let from = Presentation::new("", "");
        Presentation { id, name, created_at: now, updated_at: now, style, theme, webcam, creator, slides, ..from }
    });
    begun.kept(app, &made.id);
    Ok(Making::Now(Box::new(made)))
}

// ---- a look at one -------------------------------------------------------------------------------------------------

fn view(desk: &mut Desk<'_>, slide: Option<&Element>) -> Result<Reply, String> {
    let p = open(desk.app).ok_or("There is no presentation open.")?;
    let word = content(slide).ok_or("Give slide: its id or number.")?;
    let at = slide_at(&p, word).ok_or_else(|| format!("No slide {word}; there are {}.", p.slides.len()))?;
    let id = p.slides[at].id.clone();
    desk.app.with(|present: &mut Presentations, _| present.turn_to(Some(&id)));
    let Some(session) = shown_to(desk) else { return Ok(looked(desk.app, &p, at, None).into()) };
    let app = &*desk.app;
    let Ok(fonts) = Fonts::new() else { return Ok(looked(app, &p, at, None).into()) };
    let kit = Kit::new(fonts, *tokens().colors(Look::Light, false), 1.0);
    let until = Instant::now() + PATIENCE;
    // Nothing else is sure to wake the window once its time is up.
    let bell = Work::begin("present: look", app.waker.clone(), move |asked, tell| {
        while !asked.stopped() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(100));
        }
        tell.say(());
    })?;
    Ok(Reply::Waits(Box::new(move |app| {
        let picture = match drawn(&kit, app, &p, at) {
            Some(picture) => Some(picture),
            None if Instant::now() < until => return Poll::Pending,
            None => None,
        };
        bell.stop();
        let Some(picture) = picture else { return Poll::Ready(looked(app, &p, at, None).into()) };
        let (p, session, root) = (Arc::clone(&p), session.clone(), app.folder.clone());
        Poll::Ready(away(
            app,
            "present: look",
            move |_| pressed(&picture).zip(root).map(|(of, root)| (pictures::keep(&root, &session, &of), of)),
            move |app, kept| match kept {
                Some((Ok(sent), of)) => {
                    let data = Some(base64(&of.bytes));
                    looked(app, &p, at, Some(Image { data, ..sent })).into()
                }
                Some((Err(why), _)) => Reply::Threw(why),
                None => looked(app, &p, at, None).into(),
            },
        ))
    })))
}

/// The conversation a slide is shown to as a picture: its model surely sees, and talks to the app itself: a command-line app's
/// tools answer in words alone.
fn shown_to(desk: &Desk<'_>) -> Option<String> {
    let prefs = desk.prefs();
    let connection = prefs.connection()?;
    if sight::of(&connection.provider, &connection.model) != Sight::Yes {
        return None;
    }
    let wire = providers::by_id(Some(&connection.provider))?.wire;
    if matches!(wire, Wire::ClaudeCli | Wire::CodexCli) {
        return None;
    }
    Some(desk.talk.session.as_ref()?.id.clone())
}

/// The slide drawn with every build done, once each of its pictures is here.
fn drawn(kit: &Kit, app: &mut App, p: &Arc<Presentation>, at: usize) -> Option<Picture> {
    app.with(|present: &mut Presentations, app| {
        let show = present.stands.show(p);
        let frame = *Kind::Png.frames(&show, &[i32::try_from(at).ok()?]).first()?;
        let cards = Cards::new(kit, app, present, Place::Out, p);
        let picture = stand::finished(&cards, p, &show, frame, SEEN)?;
        (!cards.waiting.get()).then_some(picture)
    })
}

fn pressed(picture: &Picture) -> Option<Attached> {
    let mut surface = surfaces::raster_n32_premul(SEEN)?;
    surface.canvas().draw_picture(picture, None, None);
    let png = surface.image_snapshot().encode(None, EncodedImageFormat::PNG, None)?;
    let bytes = Arc::new(png.as_bytes().to_vec());
    Some(Attached { id: 0, bytes, mime: "image/png".into(), size: SEEN, shown: None })
}

fn looked(app: &App, p: &Presentation, at: usize, picture: Option<Image>) -> Answer {
    let name = |id: i32| card_name(app, id);
    let i = i32::try_from(at).unwrap_or(i32::MAX);
    let problems = present_report::check(p, i);
    let mut out = String::new();
    if picture.is_some() {
        out += "The slide as the audience sees it, every build done, is attached as a picture (960 \u{d7} 540). Judge color, balance and crowding from it.\n";
    }
    let title = &p.slides[at].title;
    let title = if kotlin::is_blank(title) { "(untitled)" } else { title };
    let _ = writeln!(out, "Slide {} of {}: {title}", at + 1, p.slides.len());
    if let Some(words) = present_report::deck_words(p, i, &name) {
        let _ = writeln!(out, "Deck: {words}");
    }
    if problems.is_empty() {
        out += "Reads well: nothing on the camera or off the slide, the words are big and clear enough.\n";
    } else {
        out += "To fix:\n";
        for problem in &problems {
            let _ = writeln!(out, "- {problem}");
        }
    }
    let summary = if problems.is_empty() {
        format!("Looked at slide {}: reads well", at + 1)
    } else {
        format!("Looked at slide {}: {} to fix", at + 1, problems.len())
    };
    Answer { pictures: picture.into_iter().collect(), ..Answer::ok(kotlin::trim(&out), summary) }
}
