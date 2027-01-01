//! `OperatorOperate`: what Claude at the person's desk does there, as the person: one of the desk's actions, one of Ai's
//! tools, a change of the settings, a crew's write kept or undone, a word shown in the app.
//!
//! In front of each, in this order: the answer it had before, when it was asked before under the same id; the target lock
//! ([`Center::lock_handing_over`]); then the tool's own refusals, the 30-day law ([`law`]) among them. A call that acts is
//! written in the app's log before it does, by its tool and what it was asked, and in the operator's own once it has ended.

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use neue_core::ai::chat::{ToolResult, ToolUse};
use neue_core::ai::operator::operator_evidence::{self, OperatorEvidence};
use neue_core::ai::tool_spec::{self, ToolSpec};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::operator::operator_files::{self, PAGE};
use neue_core::operator::operator_requests::{self, OperatorRequests};
use neue_core::operator::{operator_lock, operator_log, operator_reach, operator_tools as names};
use neue_core::stored::generated::AiPrefs;
use neue_core::world::world_codec;
use neue_host::Host;
use neue_pages::phone_preview::Viewport;
use neue_pages::reader::page as reader;
use neue_pages::shell::{Note, PageId};
use neue_pages::tools::{self, Caller, Ends, Operator, Seen};
use neue_pages::world::Worlds;

use crate::center::{Center, held};
use crate::desk::Desk;
use crate::keys::Keys;
use crate::window::Late;
use crate::words::take;

mod campaign;
mod catalogue;
pub(crate) mod crew;
mod goal;
mod lab;
pub mod law;
mod prefs;
mod say;
mod versions;

use law::DeskLaw;

/// `NOTE_CAP`.
pub const NOTE_CAP: usize = 600;
/// `PAGES_MAX`, `PAGES_KEPT_MS`: long answers kept for their next pages.
const PAGES_MAX: usize = 20;
const PAGES_KEPT_MS: i64 = 10 * 60_000;
/// How long a note of Claude's is shown.
const SHOWN_MS: i64 = 15_000;

const NO_PHONE: &str = "Open the phone preview first with PHONE_OPEN.";
/// Before what the app said of an action.
const SAYS: &str = " The app says: ";
const DISMISS_FIRST: &str = "Dismiss Duel Companion first.";

/// What a call came to; an error is a refusal in words.
pub type Operated = Result<String, String>;

/// The tools that operate and are here.
#[must_use]
pub fn served() -> Vec<ToolSpec> {
    let here = [
        names::ACTION,
        names::AI_TOOL,
        names::SET_PREFS,
        names::CREW,
        names::NOTE,
        names::AI_SAY,
        names::UPDATE,
        names::RESTART,
        names::LAB,
        names::CAMPAIGN,
        names::GOAL,
    ];
    names::operate().into_iter().filter(|t| here.contains(&t.name.as_str())).collect()
}

/// What is kept between two calls.
#[derive(Default)]
pub(crate) struct Kept {
    requests: Mutex<Option<OperatorRequests>>,
    evidence: Mutex<OperatorEvidence>,
    /// Long answers, the oldest first: the call each is of, when, and the whole of it with every key out.
    pages: Mutex<VecDeque<(String, i64, String)>>,
    /// The waits for Ai's tools, let go of as the server closes.
    waits: Mutex<Vec<(String, Ends)>>,
    calls: AtomicU64,
    /// How often the server has closed: a wait that was begun before one ends.
    closings: AtomicU64,
    /// The deck on the builder as Claude last read or changed it (B1848).
    sees: Mutex<Option<Seen>>,
    /// An update or a restart is under way (`OperatorUnattended.underway`).
    under_way: AtomicBool,
}

impl Kept {
    /// The server is closing: whoever waits for the app is told so.
    pub(crate) fn let_go(&self) {
        self.closings.fetch_add(1, Ordering::SeqCst);
        for (_, ends) in std::mem::take(&mut *held(&self.waits)) {
            ends();
        }
    }
}

/// `ToolArgs.string(input, key)?.trim()?.takeIf { it.isNotEmpty() }`.
fn trimmed<'a>(input: &'a Object, key: &str) -> Option<&'a str> {
    tool_spec::string(input, key).map(kotlin::trim).filter(|s| !s.is_empty())
}

/// Whether an action, by its name, changes the deck on the builder.
fn edits_the_deck(name: &str) -> bool {
    const ALL: [DeskAction; 10] = [
        DeskAction::Undo,
        DeskAction::Redo,
        DeskAction::Save,
        DeskAction::PoolAdd,
        DeskAction::PoolAddToSide,
        DeskAction::RemoveSelected,
        DeskAction::GroupArrangement,
        DeskAction::NewGroup,
        DeskAction::NextArt,
        DeskAction::PreviousArt,
    ];
    ALL.iter().any(|action| kotlin::equals_ignore_case(action.name(), name))
}

/// `providersInPlay()`: what a run started now would use: the panel's connection, and every one a route names.
fn providers(ai: &AiPrefs) -> Vec<Option<String>> {
    let routes = ai.routes.roles.0.iter().map(|(_, route)| route.connection.as_str());
    let named = ai.connection().map(|c| c.id.as_str()).into_iter().chain(routes);
    let ids = named.chain(ai.route_connections.0.iter().map(|(_, id)| id.as_str()));
    ids.filter_map(|id| ai.connections.iter().find(|c| c.id == id)).map(|c| Some(c.provider.clone())).collect()
}

fn shell_refusal(ai: &AiPrefs, what: &str, began: &[String]) -> Option<String> {
    let mut all = providers(ai);
    all.extend(began.iter().cloned().map(Some));
    operator_reach::shell_refusal(&all.iter().map(Option::as_deref).collect::<Vec<_>>(), what)
}

impl Center {
    /// `run(name, input, who)`: once a request id: one asked again is given its first answer, over a restart too.
    pub fn operates(&self, name: &str, input: &Object) -> Operated {
        let Some(id) = trimmed(input, names::REQUEST_ID) else { return self.once(name, input) };
        // Kept on the disk, so with no key in it, and that before it is cut.
        let id = take(&Keys::new(&self.keys()).withhold(id), operator_requests::ID_MAX);
        let before = {
            let mut kept = held(&self.operating.requests);
            kept.get_or_insert_with(|| self.requests()).before(&id, name, self.at())
        };
        if let Some(a) = before {
            return if a.error { Err(a.text) } else { Ok(a.text) };
        }
        let out = catch_unwind(AssertUnwindSafe(|| self.once(name, input)));
        let answered = |text: &str, error: bool| {
            let text = Keys::new(&self.keys()).withhold(text);
            let mut kept = held(&self.operating.requests);
            let line = kept.get_or_insert_with(|| self.requests()).after(&id, name, &text, error, self.at());
            self.keep_request(&line);
        };
        match out {
            Ok(out) => {
                answered(out.as_ref().unwrap_or_else(|why| why), out.is_err());
                out
            }
            Err(threw) => {
                answered("It failed", true);
                resume_unwind(threw)
            }
        }
    }

    /// The day's answers of the launches before, the file made small again.
    fn requests(&self) -> OperatorRequests {
        let mut kept = OperatorRequests::default();
        if let Some(was) = self.read_file(operator_requests::FILE) {
            // An older build kept them as they came.
            let text = Keys::new(&self.keys()).withhold(&was);
            kept.restore(&text, self.at());
            let lines: Vec<&str> = text.lines().collect();
            if lines.len() > operator_requests::MAX || text != was {
                let last = lines[lines.len().saturating_sub(operator_requests::MAX)..].join("\n") + "\n";
                self.write_whole(operator_requests::FILE, &last);
            }
        }
        kept
    }

    /// An answer kept, at the end of the others. It is never let go of for the file's size alone: a request asked again after a
    /// restart would be done twice.
    fn keep_request(&self, line: &str) {
        let at = format!("{}/{}", operator_log::FOLDER, operator_requests::FILE);
        let root = Desk::data(self);
        let kept =
            root.create_dir(operator_log::FOLDER).and_then(|()| root.append_entry(&at, format!("{line}\n").as_bytes()));
        if let Err(why) = kept {
            self.says(&format!("Claude at your desk: an answer could not be kept ({why})"));
        }
    }

    /// `onMain(block)`: done by the window between two events, or said not to have been.
    fn in_window(&self, does: impl FnOnce(&mut Host) -> Operated + Send + 'static) -> Operated {
        self.window().does(does).unwrap_or_else(|why| Err(late(why)))
    }

    fn once(&self, name: &str, input: &Object) -> Operated {
        if name == names::CREW {
            crew::names_one(input)?;
        }
        let reach = operator_lock::reach_of(name, input);
        if operator_lock::acts(reach) {
            // The lock, with whatever holds it handed over: a client that has no desk_inbox is never held without end.
            let keeps = name == names::CREW && trimmed(input, "op") == Some("keep");
            let read_first = || self.keep_needs_read(&self.targets(input)).filter(|_| keeps);
            if let Some(mut why) = self.lock_handing_over(reach) {
                // A Keep made again at once would be refused for this, after it was told that nothing holds it (B1770). Said before the message, which is
                // Ai's words.
                if let Some(first) = read_first() {
                    let at = why.words.find("\n\n").unwrap_or(why.words.len());
                    why.words.insert_str(at, &format!(" But before a Keep: {}", first.words));
                }
                return Err(why.said());
            }
            if let Some(why) = read_first() {
                return Err(why.said());
            }
        }
        if operator_lock::acts(reach) || name == names::NOTE {
            // Kotlin writes a call down once it has ended: one that brings the app down is in neither log.
            // What it was asked with is in the operator's own log: this one may be sent to somebody, and names no deck.
            let key = match name {
                names::ACTION => "action",
                names::AI_TOOL => "tool",
                _ => "op",
            };
            let what = trimmed(input, key);
            // The app's own words for these are single words, so nothing else a call held there is written.
            let plain = |what: &&str| what.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && what.len() <= 40;
            let what = what.filter(plain).map(|what| format!(" ({what})")).unwrap_or_default();
            self.says(&format!("Claude at your desk: {name} begins{what}"));
        }
        match name {
            names::ACTION => self.action(input),
            names::AI_TOOL => self.ai_tool(input),
            names::SET_PREFS => self.set_prefs(input),
            names::CREW => self.crew(input),
            names::NOTE => self.note(input),
            names::AI_SAY => self.say(input),
            names::UPDATE => self.update(input),
            names::RESTART => self.restart(input),
            names::LAB => self.lab(input),
            names::CAMPAIGN => self.campaign(input),
            names::GOAL => self.goal(input),
            _ => Err(format!("No operate tool named {name}")),
        }
    }

    fn action(&self, input: &Object) -> Operated {
        let name = trimmed(input, "action").ok_or("Which action? action is required.")?.to_string();
        let phone = match tool_spec::string(input, "window") {
            None | Some("desktop") => false,
            Some("phone") => true,
            Some(_) => return Err("Choose desktop or phone.".to_string()),
        };
        match kotlin::lowercase(&name).as_str() {
            "phone_open" => {
                let side = |key: &str, usual: i32| u16::try_from(tool_spec::int(input, key).unwrap_or(usual)).ok();
                let view = side("width_dp", 390).zip(side("height_dp", 780)).and_then(|(w, h)| Viewport::new(w, h));
                let view = view.ok_or(
                    "Choose a phone size with a short edge of 280\u{2013}599 dp and a long edge of 480\u{2013}1280 dp.",
                )?;
                return self.in_window(move |host| {
                    host.app.preview = Some(view);
                    host.follow_preview();
                    let (width, height) = view.size();
                    Ok(format!(
                        "Opening the phone preview at {width} \u{d7} {height} dp. Use window=phone. Both windows edit the \
                         same data."
                    ))
                });
            }
            "phone_close" => {
                return self.in_window(|host| {
                    host.app.preview = None;
                    host.follow_preview();
                    Ok("Closed the phone preview.".to_string())
                });
            }
            "phone_rotate" => {
                return self.in_window(|host| {
                    let view = host.app.preview.ok_or(NO_PHONE)?;
                    host.app.preview = Some(view.rotated());
                    host.follow_preview();
                    Ok("Rotated the phone preview.".to_string())
                });
            }
            _ => {}
        }
        // Read before the window is asked: what the person decided lies in files.
        let law = self.law()?;
        let desk = self.shared().ok_or("The app is closing.")?;
        self.in_window(move |host| {
            // The deck on the builder is the one Claude last saw there, or it hears of the other first.
            let edits = !phone && host.app.page() == PageId::Builder && edits_the_deck(&name);
            let stamp = |host: &Host| {
                let (id, edits, name) = host.app.builder.stamp();
                (id.map(str::to_string), edits, name.to_string())
            };
            let was = stamp(host);
            if edits {
                let mut sees = held(&desk.operating.sees);
                let moved = sees.as_ref().and_then(|deck| deck.moved(&host.app));
                *sees = Some(Seen::now(&host.app));
                if let Some(why) = moved {
                    return Err(why);
                }
            }
            if phone {
                let done = host.in_preview(|phone| run_action(phone, &law, &name));
                done.unwrap_or_else(|| Err(NO_PHONE.to_string()))
            } else {
                let done = run_action(host, &law, &name);
                if stamp(host) == was {
                    return done;
                }
                *held(&desk.operating.sees) = Some(Seen::now(&host.app));
                let unkept = host.keep_deck().map(|why| format!(" {why}")).unwrap_or_default();
                done.map(|said| said + &unkept)
            }
        })
    }

    /// The deck `input` names, or the one open in the builder, with its name: one that is saved.
    fn saved_deck(&self, input: &Object) -> Result<(String, String), String> {
        let asked = trimmed(input, "deck").map(str::to_string);
        let deck = self.window().does(move |host| {
            let id =
                asked.or_else(|| host.app.builder.deck_id.clone()).ok_or("Open a saved deck first, or name one.")?;
            let library = host.app.library.as_deref().ok_or("The library is not open.")?;
            let stored =
                neue_store::decks::by_id(library, &id).map_err(|_| "The library could not be read just now.")?;
            stored.map(|stored| (id.clone(), stored.entry.name)).ok_or("There is no such deck in the library.")
        });
        deck.map_err(late)?.map_err(str::to_string)
    }

    fn ai_tool(&self, input: &Object) -> Operated {
        const MORE: &str = "and offset";
        // What Ai's tools are, which is no run of one: it says what the app would offer, whether Ai is on or not.
        if let Some(about) = tool_spec::string(input, "about") {
            let about = about.to_string();
            return self.in_window(move |host| catalogue::about(&catalogue::offered(host), kotlin::trim(&about)));
        }
        // The rest of a long answer, by its id.
        if let Some(id) = tool_spec::string(input, "page_of") {
            let kept = held(&self.operating.pages);
            let at = self.at();
            let whole = kept.iter().find(|(of, when, _)| of == id && at - when <= PAGES_KEPT_MS);
            let (_, _, text) =
                whole.ok_or_else(|| format!("No kept answer {id}: it is kept ten minutes. Run the tool again."))?;
            let offset = tool_spec::int(input, "offset").unwrap_or(0);
            return Ok(operator_files::page(text, offset, &format!("page_of={id} {MORE}")));
        }
        let tool = trimmed(input, "tool").ok_or(catalogue::WHICH)?.to_string();
        let args = input.get("input").and_then(Element::as_object).cloned().unwrap_or_default();
        let (law, named, given) = (self.law()?, tool.clone(), args.clone());
        // What only the window knows, and the way to its tools.
        let asked = self.window().does(move |host| {
            let ai = &host.app.settings().ai;
            if !ai.enabled {
                return Err("Ai is off in this app: its tools do not run.".to_string());
            }
            if let Some(why) = operator_reach::tool_refusal(&named, &given).or_else(|| shell_refusal(ai, &named, &[])) {
                return Err(why);
            }
            // Under the companion no page of the app's is looked at, and no tool answered.
            if host.companion.is_some() {
                return Err(DISMISS_FIRST.to_string());
            }
            catalogue::will_do(&catalogue::offered(host), &named, &given)?;
            let calls = host.app.with(|tools: &mut tools::Host, _| tools.calls());
            Ok((calls, Seen::now(&host.app), host.app.builder.stamp().1))
        });
        let (calls, there, edits) = asked.map_err(late)??;
        let sees = held(&self.operating.sees).clone();
        let n = self.operating.calls.fetch_add(1, Ordering::SeqCst);
        let id = format!("operator-{}-{n}", self.at());
        // What proves a number it writes: what Ai's tools answered Claude under this scope, never the panel's conversation.
        let scope = operator_evidence::name(tool_spec::string(input, "scope"));
        let turns = held(&self.operating.evidence).turns(&scope, self.at());
        let call = ToolUse { id: id.clone(), name: tool, input: args, extra: None, extra_from: String::new() };
        // For this one call: a tool that runs others inside it calls them as anybody does.
        let caller = move || Caller {
            operator: Some(Operator { own: true, turns, law: law.shared(), sees }),
            ..Caller::default()
        };
        let waiting = calls.ask(call.clone(), caller);
        held(&self.operating.waits).push((id.clone(), waiting.ends()));
        let came = waiting.wait();
        held(&self.operating.waits).retain(|(of, _)| *of != id);
        let mut result = came.ok_or("This server closed before the app answered: whether it was done is not known.")?;
        self.after_the_builder(&mut result, (&call.name, &call.input), (there, edits));
        // Once, before anything of it is kept, cut into pages or written: what proves a number is copied into the deck's own
        // files, and a key across a page's edge would be told in two halves.
        let keys = Keys::new(&self.keys());
        result.content = keys.withhold(&result.content);
        let asked = match json::parse_strict(&keys.withhold(&json::to_text(&Element::Object(call.input)))) {
            Ok(Element::Object(asked)) => asked,
            _ => Object::default(),
        };
        let text = result.content.clone();
        let is_error = result.is_error;
        held(&self.operating.evidence).keep(&scope, ToolUse { input: asked, ..call }, result, self.at());
        let said = |text: String| if is_error { Err(text) } else { Ok(text) };
        if kotlin::length(&text) <= PAGE {
            return said(text);
        }
        let page = operator_files::page(&text, 0, &format!("page_of={id} {MORE}"));
        let mut pages = held(&self.operating.pages);
        let now = self.at();
        pages.retain(|(_, at, _)| now - at <= PAGES_KEPT_MS);
        while pages.len() >= PAGES_MAX {
            pages.pop_front();
        }
        pages.push_back((id, now, text));
        said(page)
    }

    /// What Claude knows of the deck on the builder once a tool was answered, and what was changed of it on the disk before it is told of it; where it
    /// is not, that is said. `there` is the deck as the call was made, and how often it had been edited.
    fn after_the_builder(&self, result: &mut ToolResult, (tool, input): (&str, &Object), there: (Seen, u64)) {
        let (was, edits) = (there.0.clone(), there.1);
        let after = self.window().does(move |host| {
            let edited = host.app.builder.stamp().1 != edits;
            // One that the person opened while the call ran is told of with the answer, as one that the call opened is.
            let seen = if edited { Seen::now(&host.app) } else { there.0 };
            (seen, edited.then(|| host.keep_deck()).flatten())
        });
        let Ok((seen, unkept)) = after else { return };
        if !result.is_error {
            let mut more = Vec::new();
            if seen != was {
                more.push(format!("On the builder now: {}. Before: {}.", seen.called(), was.called()));
            } else if tools::on_the_builder(tool, input)
                && operator_lock::ai_tool_changes(tool, input)
                && !result.content.contains(&was.called())
            {
                more.push(format!("The deck: {}.", was.called()));
            }
            more.extend(unkept);
            for line in more {
                result.content.push_str(&format!("\n{line}"));
            }
        }
        if tools::shows_the_builder(tool, input) {
            *held(&self.operating.sees) = Some(seen);
        }
    }

    fn note(&self, input: &Object) -> Operated {
        let text = tool_spec::string(input, "text").ok_or("text is required.")?;
        let text = take(kotlin::trim(text), NOTE_CAP);
        let words = format!("Claude: {text}");
        self.in_window(move |host| {
            host.app.notes.say(Note::new(words.clone()).lasting(SHOWN_MS));
            host.invalidate();
            Ok(format!("Shown in the app: {words}"))
        })
    }

    /// The 30-day law as the files stand now, for one call.
    fn law(&self) -> Result<DeskLaw, String> {
        let me = self.shared().ok_or("The app is closing.")?;
        Ok(DeskLaw::new(me))
    }
}

/// What is said of a window that did not answer.
fn late(late: Late) -> String {
    match late {
        Late::Unbegun => {
            "The app's window did not answer in 20 s (its frame thread is busy or hung): nothing was done. desk_status \
             and desk_log still answer."
        }
        Late::Unended => {
            "The app's window began this and had not ended it more than a minute later: whether it was done is not \
             known. desk_status and desk_log still answer."
        }
    }
    .to_string()
}

/// The palette's groups none of whose commands asks a model.
const ASKS_NOBODY: [&str; 4] = ["App", "Cards", "Deck", "Seminar"];

/// A command of the palette that is no action, by its words (improvement 28): what asks a model is held to what Ai's own actions are.
fn run_command(host: &mut Host, words: &str) -> Operated {
    if host.companion.is_some() {
        return Err(DISMISS_FIRST.to_string());
    }
    let label = host.command(words, |app, row| match row.action {
        _ if row.kais.is_some() => row.kais.map(|why| format!("\u{201c}{}\u{201d} is not run here. {why}", row.label)),
        // Run by its name, an action meets the lock and the law that hold it.
        Some(action) => {
            Some(format!("\u{201c}{}\u{201d} is the action {}: run it by that name.", row.label, action.name()))
        }
        None if ASKS_NOBODY.contains(&row.group.as_str()) => None,
        None => shell_refusal(&app.settings().ai, &row.label, &[]),
    })?;
    let says = host.app.notes.said().map(|note| format!(" The app says: {}", note.words())).unwrap_or_default();
    Ok(format!("Ran \u{201c}{label}\u{201d}.{says}"))
}

/// `runAction(target, name)`: in the window it is asked of, and whatever it changes of the settings held to the 30-day law. Every action
/// goes through here, one that is added later too.
fn run_action(host: &mut Host, law: &DeskLaw, name: &str) -> Operated {
    let done = tools::under_law(host, |host| &mut host.app, law, |host| acted(host, law, name));
    let done = done.unwrap_or_else(|(why, done)| {
        // That it ran is no news of it: only what the app said, or why it was not done.
        let more = match &done {
            Ok(said) => said.find(SAYS).map_or("", |at| &said[at..]).to_string(),
            Err(why) => format!(" {why}"),
        };
        Err(format!("{why}{more}"))
    });
    // On the disk before it is said, as desk_set_prefs has it (B567).
    host.keep_changed();
    host.invalidate();
    done
}

fn acted(host: &mut Host, law: &DeskLaw, name: &str) -> Operated {
    let is = |word: &str| kotlin::equals_ignore_case(name, word);
    if is("DUEL_COMPANION") {
        if host.in_preview(|other| other.companion.is_some()) == Some(true) {
            return Err("Companion is open in the other window.".to_string());
        }
        host.open_companion();
        return Ok("Opened Duel Companion.".to_string());
    }
    if is("OPEN_GUIDE") {
        let deck = host.app.builder.deck_id.clone().ok_or("Open a saved deck first.")?;
        reader::open(&mut host.app, Some(&deck));
        host.invalidate();
        return Ok("Opened the saved deck's reader.".to_string());
    }
    let found = DeskAction::ENTRIES.iter().copied().find(|a| kotlin::equals_ignore_case(a.name(), name));
    let Some(action) = found else { return run_command(host, name) };
    if DeskAction::AI.contains(&action)
        && let Some(why) = shell_refusal(&host.app.settings().ai, action.name(), &[])
    {
        return Err(why);
    }
    // The builder's undo or redo, read against what the person decided of the deck; the other two pages' are their own.
    let steps = matches!(action, DeskAction::Undo | DeskAction::Redo);
    if steps && let Some(why) = tools::steps_nothing(host.app.page()) {
        return Err(format!("{} {why}", action.name()));
    }
    if steps
        && !matches!(host.app.page(), PageId::Present | PageId::Duel)
        && let Some(why) = tools::steps_refused(&host.app, law, action == DeskAction::Redo, 1)
            .or_else(|| tools::step_not_claudes(&host.app, action == DeskAction::Redo))
    {
        return Err(why);
    }
    let editor = host.app.held::<Worlds>().and_then(|w| w.editor_path.as_deref());
    let python = editor.and_then(world_codec::lang) == Some(world_codec::LANG_PY);
    if let Some(why) = operator_reach::action_refusal(action, python) {
        return Err(why.to_string());
    }
    if host.companion.is_some() {
        if action != DeskAction::Dismiss {
            return Err(DISMISS_FIRST.to_string());
        }
        host.companion_back();
    } else {
        host.act(action).ok_or("No window is open, so nothing was done.")?;
    }
    let says = host.app.notes.said().map(|note| format!("{SAYS}{}", note.words())).unwrap_or_default();
    Ok(format!("Ran {}.{says}", action.name()))
}

/// For [`Center`] as another thread's hands hold it.
pub(crate) type Shared = Arc<Center>;
