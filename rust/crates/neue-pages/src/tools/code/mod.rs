//! Ai's own code (`AiCodeTools.kt`): a package written into the open deck's library, let in on this device by the gates and a
//! critic, run on its arguments, and put where it belongs. What a package reads of the app is cards, decks, their groups and
//! the banlists: never a world's files or what Ai knows, which can change after it was let in.

use std::cell::RefCell;
use std::sync::Arc;
use std::task::Poll;

use neue_core::ai::code::admission::{Admission, Ran};
use neue_core::ai::code::agent_recipe;
use neue_core::ai::code::code_critic::{self, Verdict};
use neue_core::ai::code::code_package::{self, CodePackage};
use neue_core::ai::code::code_tools;
use neue_core::ai::crew::agent_role::AgentRole;
use neue_core::ai::helping::{Asker, Ending, Models};
use neue_core::ai::{mapper_tools, tool_spec};
use neue_core::cards::banlists::BanlistHistory;
use neue_core::duel::mapper::board_query::{self, BoardPreset};
use neue_core::json::{Element, Object};
use neue_core::kotlin;
use neue_core::model::card::{Card, Format};
use neue_core::model::deck::DeckEntry;
use neue_core::stored::generated::AiConnection;
use neue_core::world::world_api::WorldHost;
use neue_profile::DataRoot;
use neue_script::{Ears, Limits, Script};

pub(crate) use self::library::Classes;
use self::library::{Library, Played, Proposed, Shelf};
use super::helpers::Ends;
use super::learn::away;
use super::{Answer, Desk, Group, Reply, Within, mapper, units};
use crate::effects::goldfish::GoldfishRuns;
use crate::mapper::Mappers;
use crate::shell::App;
use crate::world::{WorldMount, on_worlds};

mod library;
#[cfg(test)]
mod tests;

const UNSAVED: &str = "The builder's deck is not saved yet: a code library belongs to a saved deck.";
const NO_FOLDER: &str = "there is no folder to keep it in";

/// `does` on a thread of its own, ended as whoever asked lets go of it.
fn apart<T: Send + 'static>(
    app: &mut App,
    name: &'static str,
    does: impl FnOnce(&Ending) -> T + Send + 'static,
    then: impl FnOnce(&mut App, T) -> Reply + 'static,
) -> Reply {
    let ending = Ending::default();
    let ends = Ends(ending.clone());
    let then = move |app: &mut App, came: T| {
        let _ = &ends;
        then(app, came)
    };
    away(app, name, move |_| does(&ending), then)
}

/// `restale(deck)`: the numbers of packages no longer in use, or not let in here, made stale in the deck's ledger.
pub(crate) fn restale(app: &App, deck: &str) -> Result<(), String> {
    let shelf = Shelf::new(app.folder.clone().ok_or(NO_FOLDER)?);
    library::restale(&shelf, deck)
}

fn refusal(why: &str) -> Verdict {
    Verdict { gate: code_critic::closed(why), model: String::new() }
}

/// The app cut to cards, decks, groups and banlists (`cardsAndDecks`): no files, games, combos, field, duel or knowledge.
struct CardsAndDecks(neue_script::Host);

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

/// `sandboxed(host, code, millis)`: the World's own sandbox, over so much time.
fn sandboxed(host: &neue_script::Host, code: &str, millis: u64, ending: &Ending) -> Ran {
    let ends = ending.clone();
    let ears = Ears { stop: Arc::new(move || ends.over()), ..Ears::default() };
    let limits = Limits { millis, ..Limits::default() };
    let r = neue_script::run(limits, Script { code, name: "package.js", data: true }, host, &ears);
    let timed_out = !r.ok && r.err.starts_with("Stopped");
    Ran { data: r.data, err: if r.ok { String::new() } else { r.err }, timed_out }
}

/// What a call needs of the app, taken from it before the call goes on without the window.
struct Bench {
    shelf: Shelf,
    host: neue_script::Host,
    phone: bool,
    /// Whoever can reach a model, its critic among what it answers.
    models: Option<Arc<dyn Models>>,
    /// Who asks: the caller's own connection, else the run's, else the panel's.
    by: Asker,
}

/// The connection a critic is asked on, and whose crew asks.
type Asks = (Option<AiConnection>, Option<(String, String)>);

impl Bench {
    fn of(app: &mut App, (within, own): (Within, Option<String>), (connection, crew): Asks) -> Result<Self, String> {
        let shelf = Shelf::new(app.folder.clone().ok_or(NO_FOLDER)?);
        // It asks for no lists where nothing may be reached.
        let host = on_worlds(app, |w, app| {
            w.kept_lists = within.kept_lists;
            w.goes_by(own);
            let host = w.host_now(app);
            w.kept_lists = false;
            w.goes_by(None);
            host
        });
        let host: neue_script::Host = Arc::new(CardsAndDecks(host));
        let prefs = app.settings().ai.clone();
        let (session, soul) = (String::new(), String::new());
        let (name, deck) = (prefs.name.clone(), app.builder.deck_id.clone());
        let by = Asker { session, connection, prefs, name, soul, tools: Vec::new(), deck, crew };
        Ok(Self { shelf, host, phone: app.builder.form.phone(), models: app.models.clone(), by })
    }

    /// `critique(p, a)`: whatever keeps a critic from judging it is a refusal.
    fn judge(&self, p: &CodePackage, a: &Admission, ending: &Ending) -> Verdict {
        if self.by.connection.is_none() {
            return refusal("no connection is set up");
        }
        let Some(models) = &self.models else { return refusal("no model can be asked here") };
        models.critic(&self.by, (p, a), ending).unwrap_or_else(|| refusal("it was stopped"))
    }

    fn with<R>(&self, ending: &Ending, does: impl FnOnce(&Library<'_>) -> R) -> R {
        does(&Library {
            files: &self.shelf,
            run_js: &|code, millis| sandboxed(&self.host, code, millis, ending),
            stopped: &|| ending.over(),
            phone: self.phone,
            now: &crate::library::now,
            critic: &|p, a| self.judge(p, a, ending),
            run_ms: library::RUN_MS,
            gate_ms: library::GATE_MS,
        })
    }
}

/// `classifiers(deck)`: the deck's classifiers in use and admitted here, by name.
pub(crate) fn classifiers(root: &DataRoot, deck: &str) -> Vec<String> {
    library::classifiers(&Shelf::new(root.clone()), deck)
}

/// Shootout's hands sorted by a classifier of the deck's, on a thread of its own.
pub(crate) struct Sorts(Bench);

impl Sorts {
    pub(crate) fn of(app: &mut App) -> Result<Self, String> {
        Bench::of(app, (Within::default(), None), (None, None)).map(Self)
    }

    /// `classify(deck, name, hands)`.
    pub(crate) fn classify(&self, deck: &str, name: &str, hands: &[(String, Vec<i32>)]) -> Result<Classes, String> {
        self.0.with(&Ending::default(), |library| library.classify(deck, name, hands))
    }
}

/// `code_propose`, `code_admit`, `code_run` and `code_apply`; `code_list` is with the roles.
pub(super) struct Code;

impl Group for Code {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        if !matches!(name, "code_propose" | "code_admit" | "code_run" | "code_apply") {
            return None;
        }
        Some(called(desk, name, i).unwrap_or_else(|why| Answer::fail(why).into()))
    }
}

fn called(at: &mut Desk<'_>, name: &str, i: &Object) -> Result<Reply, String> {
    let string = |key: &str| tool_spec::string(i, key).unwrap_or_default().to_string();
    let named = tool_spec::string(i, "deck_id").filter(|id| !kotlin::is_blank(id) && *id != "open");
    let deck = named.map(String::from).or_else(|| at.app.builder.deck_id.clone()).ok_or(UNSAVED)?;
    let own = at.caller.agent.as_ref().and_then(|agent| agent.connection.clone());
    let connection = own.or_else(|| at.talk.run_connection.clone()).or_else(|| at.prefs().connection().cloned());
    let (within, own_deck) = (at.caller.within, at.caller.own_deck());
    let crew = super::helpers::crew_of(at);
    let app = &mut *at.app;
    let (package, args) = (string("name"), string("args"));
    if name == "code_propose" {
        let path = string("path");
        let read = |app: &mut App, path: &str| on_worlds(app, |w, _| w.read(path));
        let main =
            read(app, &path).ok_or_else(|| format!("No file {path} in the open world: world_write it first."))?;
        let beside = format!("{}.test.js", path.strip_suffix(".js").unwrap_or(&path));
        let tests = read(app, &beside).unwrap_or_default();
        if !code_package::valid_name(&package) {
            return Err("A package's name is letters, digits and _, starting with a letter.".to_string());
        }
        let author = connection.as_ref().map(|c| c.model.clone()).unwrap_or_default();
        let (kind, summary, example) = (string("kind"), string("summary"), string("example"));
        let of = Proposed { name: package, kind, summary, main, tests, example, author };
        let bench = Bench::of(app, (within, own_deck), (connection, crew))?;
        let made = move |ending: &Ending| bench.with(ending, |library| library.propose(&deck, of));
        return Ok(apart(app, "a package judged", made, |_, said| said.into()));
    }
    let bench = Bench::of(app, (within, own_deck), (connection, crew))?;
    Ok(match name {
        "code_run" => {
            let ran = move |ending: &Ending| bench.with(ending, |library| library.run(&deck, &package, &args));
            apart(app, "a package run", ran, |_, said| said.into())
        }
        "code_admit" => {
            let made = move |ending: &Ending| bench.with(ending, |library| library.admit_in_use(&deck, &package));
            apart(app, "a package judged", made, |_, said| said.into())
        }
        _ => applied(app, bench, deck, package, args),
    })
}

/// What `code_apply` found a package to be.
enum Applies {
    Said(Result<Answer, String>),
    Target(Box<Played>),
}

/// `apply(deck, name, args)`: a classifier's answer kept as a reading of its own; a target's end board among the goldfish's and
/// its preset among the Mapper's: Ai's, named for the package, beside the person's and never over them.
fn applied(app: &mut App, bench: Bench, deck: String, name: String, args: String) -> Reply {
    let of = deck.clone();
    let ran = move |ending: &Ending| {
        bench.with(ending, |library| match library.ran(&of, &name, &args, false) {
            Err(why) => Applies::Said(Ok(Answer::fail(why))),
            Ok(r) if r.p.kind == "classifier" => Applies::Said(library.reading(&of, &r)),
            Ok(r) if r.p.kind != "target" => Applies::Said(Ok(Answer::fail(format!(
                "{} is a {}: code_apply puts a target or a classifier where it belongs; code_run runs the rest.",
                r.p.name, r.p.kind
            )))),
            Ok(r) => Applies::Target(Box::new(r)),
        })
    };
    apart(app, "a package run", ran, move |app, found| match found {
        Applies::Said(said) => said.into(),
        Applies::Target(r) => target(app, deck, &r),
    })
}

/// A target's answer put where it belongs, the goldfish's end board first.
fn target(app: &mut App, deck: String, r: &Played) -> Reply {
    let Some(o) = r.answer.as_ref().and_then(Element::as_object) else {
        return Answer::fail(format!("{}'s answer is not a target.", r.p.name)).into();
    };
    let named = format!("{}@{}", r.p.name, r.p.version);
    let own = tool_spec::string(o, "name").unwrap_or(&r.p.name);
    let label = format!("{own} (Ai's code {named})");
    let preset = o.get("mapper").and_then(Element::as_object).cloned();
    let why = units(&format!("Ai's code {named}: {}", r.p.summary), 200);
    let (name, board, of) = (r.p.name.clone(), o.get("goldfish").cloned(), deck.clone());
    let rest = move |app: &mut App, mut said: Vec<String>, label: &str| -> Reply {
        let (name, named) = (name.clone(), named.clone());
        let over = move |said: &[String]| -> Reply {
            if said.is_empty() {
                let why = format!("{name}'s answer names neither a goldfish end board nor a Mapper preset.");
                return Answer::fail(why).into();
            }
            let words = format!("Put into {}, marked as Ai's code.", said.join(" and "));
            Answer::ok(words, format!("Applied {named}")).into()
        };
        let Some(fields) = preset else { return over(&said) };
        let label = label.to_string();
        opened(app, deck, move |app| {
            if let Err(why) = keep_preset(app, &fields, &label, &why) {
                return Answer::fail(why).into();
            }
            said.push(format!("the Mapper's presets as \u{201c}{label}\u{201d}"));
            over(&said)
        })
    };
    let Some(board) = board else { return rest(app, Vec::new(), &label) };
    let put = app.with(|g: &mut GoldfishRuns, app| g.put_ai_target(app, &of, &label, board, crate::library::now()));
    let mut rest = Some(rest);
    Reply::Waits(Box::new(move |app| match put.try_recv() {
        Err(std::sync::mpsc::TryRecvError::Empty) => Poll::Pending,
        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
            Poll::Ready(Reply::Threw("it ended without a word".to_string()))
        }
        Ok(Err(why)) => Poll::Ready(Answer::fail(why).into()),
        Ok(Ok(())) => Poll::Ready(match rest.take() {
            Some(rest) => rest(app, vec![format!("the goldfish's targets as \u{201c}{label}\u{201d}")], &label),
            None => Reply::Threw("it was answered already".to_string()),
        }),
    }))
}

/// `m.open(deck).join()`: `then`, once the Mapper has read the deck's files.
fn opened(app: &mut App, deck: String, then: impl FnOnce(&mut App) -> Reply + 'static) -> Reply {
    app.with(|m: &mut Mappers, app| m.open(app, Some(&deck)));
    let mut then = Some(then);
    Reply::Waits(Box::new(move |app| {
        let (ours, reading) =
            app.with(|m: &mut Mappers, _| ((m.deck_id() == Some(&*deck)).then(|| m.loaded()), m.is_reading()));
        match (ours, then.take()) {
            (Some(true), Some(then)) => Poll::Ready(then(app)),
            (Some(false), kept) if reading => {
                then = kept;
                Poll::Pending
            }
            _ => Poll::Ready(Answer::fail("The deck's boards could not be read for its Mapper preset.").into()),
        }
    }))
}

fn keep_preset(app: &mut App, fields: &Object, label: &str, why: &str) -> Result<(), String> {
    let all = app.with(|m: &mut Mappers, _| m.presets().presets.clone());
    let same = all.iter().find(|p| kotlin::equals_ignore_case(&p.name, label));
    if same.is_some_and(|p| p.by != board_query::AI) {
        return Err(format!("\u{201c}{label}\u{201d} is the person's preset: name the package's differently."));
    }
    let (query, problems) = mapper_tools::query(fields, &BoardPreset::default(), |word| mapper::card(app, word));
    if !problems.is_empty() {
        return Err(format!("Its Mapper preset does not read: {}", problems.join("; ")));
    }
    let id = same.map(|p| p.id.clone()).unwrap_or_default();
    let made = BoardPreset { id, name: label.to_string(), why: why.to_string(), ..query };
    app.with(|m: &mut Mappers, _| {
        if m.put_ai_preset(made) {
            return Ok(());
        }
        Err(m.said.clone().unwrap_or_else(|| "The Mapper's preset could not be kept.".to_string()))
    })
}

/// `agentRole(h, ai, deck, role)`: the role an agent package of the open deck's is, its recipe read from its own answer: judged
/// here first if it arrived. `role` is "agent:" and its name.
///
/// # Errors
///
/// Why there is none, in words.
pub fn agent_role(
    app: &mut App,
    deck: &str,
    role: &str,
    by: Asks,
) -> Result<impl FnOnce(&Ending) -> Result<AgentRole, String> + Send + 'static, String> {
    let name = kotlin::trim(role.strip_prefix(agent_recipe::PREFIX).unwrap_or(role)).to_string();
    let (deck, bench) = (deck.to_string(), Bench::of(app, (Within::default(), None), by)?);
    Ok(move |ending: &Ending| {
        let r = bench.with(ending, |library| library.ran(&deck, &name, "{}", true))?;
        if r.p.kind != "agent" {
            return Err(format!("{} is a {}, not an agent.", r.p.name, r.p.kind));
        }
        Ok(agent_recipe::read(r.answer.as_ref())?.role(&r.p.name, &r.p.summary))
    })
}

/// `mount(h)`: the open deck's library read at `lib/deck/` in every world: only what this device let in, for that exact file, and
/// never written there: `code_propose` makes a new version.
pub(crate) struct DeckCode {
    shelf: Option<Shelf>,
    deck: RefCell<Option<String>>,
    /// One that is gone by in place of the open one.
    own: RefCell<Option<String>>,
}

impl DeckCode {
    pub(crate) fn of(app: &App) -> Self {
        Self {
            shelf: app.folder.clone().map(Shelf::new),
            deck: RefCell::new(app.builder.deck_id.clone()),
            own: RefCell::default(),
        }
    }
}

impl WorldMount for DeckCode {
    fn prefix(&self) -> &'static str {
        "lib/deck/"
    }

    fn follow(&self, app: &App) {
        let of = self.own.borrow().clone().or_else(|| app.builder.deck_id.clone());
        if *self.deck.borrow() != of {
            *self.deck.borrow_mut() = of;
        }
    }

    fn keeps_to(&self, deck: Option<&str>) {
        *self.own.borrow_mut() = deck.map(String::from);
    }

    fn dir(&self) -> String {
        let of = self.deck.borrow().as_deref().map(code_package::dir);
        format!("{}/{}", super::files::FOLDER, of.unwrap_or_else(|| format!("{}/none", code_package::FOLDER)))
    }

    fn readable(&self, rel: &str) -> bool {
        if rel.contains('/') || !rel.contains('@') || rel.strip_suffix(".json").is_none() {
            return false;
        }
        let (Some(files), Some(deck)) = (&self.shelf, &*self.deck.borrow()) else { return false };
        let Some(text) = files.read(&format!("{}/{rel}", code_package::dir(deck))) else { return false };
        let records = code_tools::read_admitted(files.read(&code_tools::admitted_path(deck)).as_deref());
        code_tools::admitted_here(&records, &text).is_some()
    }

    fn writable(&self, _: &str) -> bool {
        false
    }

    fn refuse(&self, _: &str, _: &str) -> Option<String> {
        Some("lib/deck/ is the deck's admitted code, read-only: code_propose makes a new version.".to_string())
    }

    fn listed(&self, app: &App) -> Vec<String> {
        self.follow(app);
        let Some(files) = &self.shelf else { return Vec::new() };
        let mut all: Vec<String> = files.names(&self.dir()).into_iter().filter(|name| self.readable(name)).collect();
        all.sort_by(|a, b| kotlin::compare(a, b));
        all
    }
}
