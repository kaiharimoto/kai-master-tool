//! Whether a call may be made, and what is written down of it (`AiHost.run`, `dispatch` and what they ask): the tiers the
//! person chose, a connection's ceiling, a crew's profile and an agent's claims, a mode's bars, and asking first.
//!
//! Kotlin suspends where this waits: [`Host::judge`] is asked again from where it stood ([`At`]).

use neue_core::ai::ai_tools;
use neue_core::ai::asked::Asked;
use neue_core::ai::chat::{Activity, MODE_AGENT, MODE_COURSE, MODE_DUEL, ToolUse};
use neue_core::ai::code::agent_recipe;
use neue_core::ai::crew::claim_scope;
use neue_core::ai::crew::crew_log;
use neue_core::ai::crew::review_targets;
use neue_core::ai::crew::run_profile::{self, RunProfile};
use neue_core::ai::crew::scope_targets;
use neue_core::ai::crew::taint;
use neue_core::ai::lab::lab_tools;
use neue_core::ai::memory::ai_memory::MemoryKind;
use neue_core::ai::memory::memory_scope::{self, MemoryScope};
use neue_core::ai::tool_spec::{self, ToolSpec};
use neue_core::ai::tool_tiers::{self, ALLOW, ASK, OFF, ToolTier};
use neue_core::ai::wire::open_ai_chat::BROKEN_ARGS;
use neue_core::json::{Element, Object};
use neue_core::kotlin;
use neue_core::stored::generated::AiConnection;
use neue_core::world::apps::app_manifest::AppManifest;
use neue_store::decks;

use super::crews::{Agent, Before, BookWrite, Read, Waits, Wrote};
use super::{Answer, Caller, Host, Step};
use crate::prep::Prep;
use crate::shell::{App, PageId};
use crate::webs::Webs;
use crate::world::Worlds;

/// `Swarms.PREFIX` and `Swarms.DRAFTED`: a Heavy Swarm unit's conversation, and what it writes, as drafts alone.
const SWARM: &str = "swarm-";
const DRAFTED: [&str; 2] = ["playbook_write", "playbook_check"];

/// `MoodTracker.finding`: tools whose answer is something found.
const FINDING: [&str; 5] = ["search_cards", "web_search", "ygopro_tournament_decks", "ygopro_player", "list_decks"];

/// Where the policy stands with a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum At {
    /// Nothing was asked yet.
    Start,
    /// The crew's root may go on.
    Budgeted,
    /// The person said yes, or was not to be asked.
    Allowed,
}

/// What is next.
pub(super) enum Next {
    /// This.
    Step(Step),
    /// It waits.
    Wait(Waits<Step>),
    /// The person is asked whether it may.
    Ask(Asked),
}

/// A call, with what the policy found of it.
pub(super) struct Judged {
    pub call: ToolUse,
    pub caller: Caller,
    /// Its input, with the deck it is judged on.
    pub input: Object,
    /// Whether the panel shows it working.
    pub shown: bool,
    /// What it needs a claim on, when it is a write that is reviewed.
    needs: Option<Vec<String>>,
    /// Those files as they were.
    before: Before,
    /// The conversation whose crew's root it is a write of.
    root: Option<String>,
    /// Whether it runs under a crew's profile.
    profiled: bool,
    /// The guide's book as `reader_guide` read and left it, when that is reviewed.
    pub book: Option<BookWrite>,
}

impl Judged {
    pub fn new(call: ToolUse, caller: Caller) -> Self {
        let input = call.input.clone();
        Judged {
            call,
            caller,
            input,
            shown: false,
            needs: None,
            before: Vec::new(),
            root: None,
            profiled: false,
            book: None,
        }
    }

    /// An agent of a crew that is no study.
    fn agent(&self) -> Option<&Agent> {
        self.caller.agent.as_ref().filter(|_| self.caller.study.is_none())
    }
}

fn no(why: impl Into<String>) -> Next {
    Next::Step(Step::Over(Answer::fail(why)))
}

fn broken(name: &str) -> String {
    format!("The input for {name} arrived cut short or was not JSON. Send it again, whole.")
}

/// Whether a call changes or deletes something.
fn writes(spec: &ToolSpec, input: &Object) -> bool {
    tool_tiers::tiers_of(spec, Some(input)).iter().any(|t| matches!(t, ToolTier::Write | ToolTier::Destructive))
}

fn given<'a>(input: &'a Object, key: &str) -> Option<&'a str> {
    tool_spec::string(input, key).map(kotlin::trim)
}

impl Host {
    /// `run(call)` up to its tool, from `at`.
    pub(super) fn judge(&mut self, app: &mut App, j: &mut Judged, at: At) -> Next {
        let name = j.call.name.clone();
        let Some(spec) = self.tools(app).into_iter().find(|t| t.name == name) else {
            return no(format!("There is no tool {name} in this version of the app."));
        };
        match at {
            At::Start => self.start(app, j, spec),
            At::Budgeted => {
                self.show(app, j, spec);
                self.permit(app, j, spec)
            }
            At::Allowed => {
                // Asked again as the tool is about to run: what was read meanwhile counts.
                if let Some(why) = self.after_outside(app, j) {
                    return no(why);
                }
                if let Some(needs) = &j.needs {
                    j.before = self.crews.snapshot(app, &spec.name, needs);
                    let deck = match &needs[..] {
                        [only] if name == "reader_guide" => only.strip_prefix("deck:"),
                        _ => None,
                    };
                    j.book = deck.map(|deck| BookWrite { deck: deck.into(), before: None, after: None });
                }
                Next::Step(self.dispatched(app, j))
            }
        }
    }

    fn start(&mut self, app: &mut App, j: &mut Judged, spec: &ToolSpec) -> Next {
        let name = spec.name.as_str();
        // A run of the lab reads the app by its handlers as they are: the lab offered it what it may ask.
        if j.caller.lab {
            let reads = lab_tools::PASS_THROUGH.contains(&name);
            return if reads { Next::Step(self.dispatched(app, j)) } else { no(lab_tools::NOT_HERE) };
        }
        // Claude at the person's desk, answered as the person: no card, the tiers read as Allow, every handler's own refusal
        // held. For the one call it was made for.
        if j.caller.operator.as_ref().is_some_and(|o| o.own) {
            if j.input.get(BROKEN_ARGS).is_some() {
                return no(format!("The input for {name} was not JSON."));
            }
            if let Some(why) = tool_spec::problem(spec, &j.input) {
                return no(why);
            }
            // Outside any conversation's mode, crew or study.
            (j.caller.study, j.caller.agent) = (None, None);
            return Next::Step(self.dispatched(app, j));
        }
        if let Some(agent) = j.agent().cloned() {
            return self.agents(app, j, spec, &agent);
        }
        let mode = self.talk.session.as_ref().map(|s| s.mode.clone());
        // At the duel table only the table's tools answer, whatever list a command-line app was given.
        if mode.as_deref() == Some(MODE_DUEL) && !ai_tools::duel().iter().any(|t| t == name) {
            return no(format!("{name} is not used at the duel table."));
        }
        if j.input.get(BROKEN_ARGS).is_some() {
            return no(broken(name));
        }
        if let Some(why) = tool_spec::problem(spec, &j.input) {
            return no(why);
        }
        // A study's step runs under its own mode, never the panel's; run for a crew, under its crew's too.
        let studying = j.caller.study.is_some();
        let mode = if studying { Some(MODE_COURSE.to_string()) } else { mode };
        let crew = j.caller.agent.as_ref().filter(|_| studying).map(|a| a.mode.clone());
        if let Some(why) = mode.iter().chain(&crew).find_map(|mode| ai_tools::barred_why(mode, name)) {
            return no(why);
        }
        if studying {
            return self.permit(app, j, spec);
        }
        // A crew's root under a budget waits while the person is asked, and reaches for no tool once it is spent.
        if let Some(session) = &self.talk.session {
            let mut asks = self.crews.before_root_tool(&session.id);
            return Next::Wait(Box::new(move |app| {
                asks(app).map(|why| match why {
                    None => Step::Judge(At::Budgeted),
                    Some(why) => Step::Over(Answer::fail(format!(
                        "{why} Write your answer now, with what the swarm found: no more tools."
                    ))),
                })
            }));
        }
        self.show(app, j, spec);
        self.permit(app, j, spec)
    }

    /// The panel told what runs, and a write of a profiled crew's root marked for its crew's review.
    fn show(&mut self, app: &mut App, j: &mut Judged, spec: &ToolSpec) {
        self.talk.working = Some(describe(&spec.name, &j.input));
        self.talk.tool = Some(spec.name.clone());
        j.shown = true;
        let Some(id) = self.talk.session.as_ref().map(|s| s.id.clone()) else { return };
        if j.caller.operator.is_none()
            && !run_profile::PROOF_TOOLS.contains(&spec.name.as_str())
            && self.crews.profile_of(&id).is_some()
            && writes(spec, &j.input)
        {
            let claimed = self.claim_needs(app, &spec.name, &j.input);
            j.needs = Some(review_targets::resources(&spec.name, &j.input, claimed)).filter(|needs| !needs.is_empty());
        }
        j.root = Some(id);
    }

    /// An agent of a crew, in a context of its own: its role's tools alone, whatever the panel is doing.
    fn agents(&mut self, app: &mut App, j: &mut Judged, spec: &ToolSpec, agent: &Agent) -> Next {
        let (name, role) = (spec.name.as_str(), &agent.role);
        if !role.tools.contains(&spec.name) {
            return no(format!("{name} is not one of a {}'s tools.", role.name));
        }
        // One deck for the checks and the tool alike: a write naming none, or "open", is given the one it is judged on.
        self.with_deck(app, name, &mut j.input);
        let input = &j.input;
        // An agent of Ai's code runs only the packages its recipe names, of the open deck.
        if role.name.starts_with(agent_recipe::PREFIX) && name == "code_run" {
            if !given(input, "name").is_some_and(|n| role.packages.iter().any(|p| p == n)) {
                let mut names = role.packages.clone();
                names.sort_by(|a, b| kotlin::compare(a, b));
                let names = if names.is_empty() { "none".to_string() } else { names.join(", ") };
                return no(format!("This agent runs only the packages its recipe names: {names}."));
            }
            let deck = given(input, "deck_id").filter(|d| !d.is_empty() && *d != "open");
            if deck.is_some_and(|d| app.builder.deck_id.as_deref() != Some(d)) {
                return no("This agent runs the open deck's packages only.");
            }
        }
        // The screen is the conversation's; a deck is read through the library.
        if claim_scope::HEADLESS.contains(&name) {
            return no(format!(
                "{name} moves the screen, which is the conversation's alone: an agent works without it."
            ));
        }
        let writes = !role.looks_only && writes(spec, input);
        let swarm = agent.crew.starts_with(SWARM);
        // A Heavy Swarm unit's writes are drafts, and only the playbook's are drafted.
        if writes && swarm && !DRAFTED.contains(&name) {
            return no(format!(
                "{name} is not drafted in a Heavy Swarm unit: write to the playbook with playbook_write."
            ));
        }
        // A draft claims nothing, and is the advisor's to judge: only another write is claimed and reviewed here.
        let needs = if writes && !swarm { self.claim_needs(app, name, input) } else { None };
        if writes && !swarm {
            let claims = self.crews.claims_of(agent);
            if let Some(why) = claim_scope::write_refusal(name, needs.as_deref(), &claims) {
                return no(why);
            }
        }
        if let Some(why) = [MODE_AGENT, &agent.mode].iter().find_map(|mode| ai_tools::barred_why(mode, name)) {
            return no(why);
        }
        if input.get(BROKEN_ARGS).is_some() {
            return no(broken(name));
        }
        if let Some(why) = tool_spec::problem(spec, input) {
            return no(why);
        }
        // The memory tool's file is the one its claim was judged on, whatever deck is opened while it waits.
        if let Some([only]) = needs.as_deref()
            && writes
            && name == "memory"
        {
            j.input.put(claim_scope::PINNED, Element::string(only.as_str()));
        }
        j.needs = needs.filter(|needs| !needs.is_empty());
        self.permit(app, j, spec)
    }

    /// `dispatch`: what the person allowed of it, by tier, under the profile of the crew it runs in.
    fn permit(&mut self, app: &mut App, j: &mut Judged, spec: &ToolSpec) -> Next {
        let (name, input) = (spec.name.as_str(), &j.input);
        let studying = j.caller.study.is_some();
        let prefs = app.settings().ai.clone();
        let ran = self.talk.run_connection.as_ref().or_else(|| prefs.connection());
        let on = judged_on(ran, j.caller.agent.as_ref().and_then(|a| a.connection.as_ref()));
        let on = on.as_ref();
        let deletes = tool_tiers::deletes(spec, Some(input));
        let person = if !studying {
            tool_tiers::policy_for(spec, Some(input), &prefs, on)
        } else if deletes && !prefs.always_allow {
            // A study is the person's own start, under its own guards: it asks before it deletes, as it always has.
            ASK.to_string()
        } else {
            ALLOW.to_string()
        };
        let proves = run_profile::PROOF_TOOLS.contains(&name);
        let crew = match &j.caller.agent {
            Some(agent) => Some(agent.crew.clone()),
            None if studying => None,
            None => self.talk.session.as_ref().map(|s| s.id.clone()),
        };
        // Stricter than the person's settings, never looser. A proof the app computes is never a profile's to block.
        let profile = crew.filter(|_| !proves).and_then(|crew| self.crews.profile_of(&crew));
        let tiers = tool_tiers::tiers_of(spec, Some(input));
        let policy = match &profile {
            None => person,
            Some(p) => tiers.iter().fold(person, |a, t| tool_tiers::stricter(&a, &p.policy(*t, &prefs, on))),
        };
        if let Some(why) = profile.as_ref().and_then(|p| self.outside_profile(app, j, spec, p)) {
            return no(why);
        }
        // What can neither wait for a Keep nor be taken back is refused once this task has read outside the app.
        j.profiled = profile.is_some();
        if let Some(why) = self.after_outside(app, j) {
            return no(why);
        }
        if policy == OFF {
            return no(tool_tiers::off_words(spec, Some(&prefs), on, Some(input)));
        }
        // A schedule shows its own whole card every time, never a shorter one before it.
        if policy != ASK || neue_core::ai::schedule_tools::names().iter().any(|t| t == name) {
            return Next::Step(Step::Judge(At::Allowed));
        }
        let (title, detail) = if deletes {
            match consequence(app, spec, input) {
                Ok(words) => words,
                Err(why) => return Next::Step(Step::Replied(super::Reply::Threw(why))),
            }
        } else {
            asking(app, spec, input, &tool_tiers::asking(spec, Some(input), &prefs, on))
        };
        // An agent never takes the panel's card: it is answered as its crew says.
        if let Some(agent) = &j.caller.agent {
            let mut asks = self.crews.ask(agent, name, &title, &detail);
            return Next::Wait(Box::new(move |app| {
                asks(app).map(|why| why.map_or(Step::Judge(At::Allowed), |why| Step::Over(Answer::fail(why))))
            }));
        }
        Next::Ask(Asked::Confirm { title, detail, action: name.to_string() })
    }

    /// `outsideRefusal`: why a task of a crew under a profile that read from outside the app may not do this at all.
    fn after_outside(&self, app: &App, j: &Judged) -> Option<String> {
        let name = j.call.name.as_str();
        if !j.profiled || !review_targets::NOT_AFTER_OUTSIDE.contains(&name) {
            return None;
        }
        let outside = match (&j.caller.agent, &self.talk.session) {
            (Some(agent), _) => self.crews.outside_of(app, &agent.crew, &agent.task),
            (None, Some(session)) => self.crews.outside_of(app, &session.id, crew_log::ROOT),
            (None, None) => return None,
        };
        review_targets::outside_refusal(name, &outside)
    }

    /// What a crew's profile refuses whatever its tiers say.
    fn outside_profile(&self, app: &mut App, j: &Judged, spec: &ToolSpec, profile: &RunProfile) -> Option<String> {
        let name = spec.name.as_str();
        if profile.bars_outside(name) {
            return Some(run_profile::INSIDE_ONLY_REFUSAL.to_string());
        }
        if claim_scope::DECK_CARDS.contains(&name) {
            return Some(claim_scope::PROPOSE.to_string());
        }
        if claim_scope::PERSONS_UNDER_A_CREW.contains(&name) {
            return Some(format!("Under a swarm, {name} is the person's: say in your report what you would do."));
        }
        if writes(spec, &j.input) {
            let targets = self.scope_targets(app, j, name);
            return profile.scope_refusal(targets.as_deref());
        }
        None
    }

    /// What is written down once a tool has answered.
    pub(super) fn finish(&mut self, app: &mut App, j: &Judged, answer: &Answer) {
        let name = j.call.name.as_str();
        if j.shown {
            self.talk.working = None;
            self.talk.tool = None;
            self.talk.found |= !answer.is_error && FINDING.contains(&name) && !answer.summary.starts_with("No ");
            if self.talk.own_loop {
                let (name, summary) = (name.to_string(), answer.summary.clone());
                self.talk.activity.push(Activity { name, summary, is_error: answer.is_error });
            }
        }
        if answer.is_error {
            return;
        }
        // What was read from outside, the reports read of agents that did, and knowledge a tainted write waits in: each
        // taints what is written after it.
        let read = if taint::reads_outside(name) {
            Some(Read::Outside(taint::source(name, &j.input)))
        } else if matches!(name, "agent_wait" | "agent_inbox" | "consult") {
            Some(Read::Reports)
        } else {
            None
        };
        let knowledge = taint::KNOWLEDGE_READS.contains(&name).then_some(Read::Knowledge);
        if let Some(agent) = j.agent() {
            read.iter().chain(&knowledge).for_each(|read| self.crews.read(&agent.crew, &agent.task, read));
            if !j.before.is_empty() {
                self.crews.wrote(app, Wrote::Agent(agent), name, &answer.summary, &j.before, j.book.as_ref());
            }
        } else if let Some(root) = &j.root {
            // What Claude's own call reads goes to Claude, never into the panel's conversation.
            if j.caller.operator.is_none() {
                read.iter().chain(&knowledge).for_each(|read| self.crews.read(root, crew_log::ROOT, read));
            }
            if !j.before.is_empty() {
                self.crews.wrote(app, Wrote::Root(root), name, &answer.summary, &j.before, j.book.as_ref());
            }
        }
    }

    // ---- what a call touches ---------------------------------------------------------------------------------------

    /// `claimNeeds`: what a write needs a claim on. The memory tool's "deck" is the web's notes for a deck in a web.
    fn claim_needs(&self, app: &mut App, name: &str, input: &Object) -> Option<Vec<String>> {
        if name == "memory" && given(input, "scope") == Some("deck") {
            let scope = scope(app)?;
            let kind = if scope.kind == MemoryKind::Web { "web" } else { "notes" };
            return Some(vec![format!("{kind}:{}", scope.id)]);
        }
        let web = web_in_view(app);
        let world = app.held::<Worlds>().and_then(|w| Some(w.open.as_ref()?.id.clone()));
        claim_scope::needed(name, input, self.claim_deck(app, name).as_deref(), web.as_deref(), world.as_deref())
    }

    /// `claimDeck`: the deck a call is about: the one a run writes the guide of, for the tools that write it.
    fn claim_deck(&self, app: &App, name: &str) -> Option<String> {
        let pinned = self.talk.session.as_ref().filter(|s| s.pins_guide()).filter(|s| {
            neue_core::ai::chat::DECK_MODES.contains(&s.mode.as_str())
                || matches!(name, "reader_guide" | "memory" | "session_report")
        });
        pinned.and_then(|s| s.deck_id.clone()).or_else(|| app.builder.deck_id.clone())
    }

    /// `withDeck`: the deck a write is judged on, put in where it names none or the open one.
    fn with_deck(&self, app: &App, name: &str, input: &mut Object) {
        let named = given(input, "deck_id").is_some_and(|d| !d.is_empty() && d != "open");
        if claim_scope::DECK_WRITES.contains(&name)
            && !named
            && let Some(deck) = self.claim_deck(app, name)
        {
            input.put("deck_id", Element::string(deck));
        }
    }

    /// `scopeTargets`: what a change touches, for a crew's scope.
    fn scope_targets(&self, app: &mut App, j: &Judged, name: &str) -> Option<Vec<String>> {
        let input = &j.input;
        // An agent's memory write is judged on the file it was pinned to.
        if let Some(pinned) = tool_spec::string(input, claim_scope::PINNED) {
            return Some(claim_scope::target(pinned).into_iter().collect());
        }
        let memory = if name == "memory" { given(input, "scope") } else { None };
        if let Some(study) = &j.caller.study {
            let open = Some(study.deck.as_str()).filter(|d| !kotlin::is_blank(d));
            if matches!(memory, Some("deck" | "guide")) {
                return Some(vec![format!("deck:{}", open.unwrap_or_default())]);
            }
            let targets = scope_targets::of(name, input, open, None)?;
            let own = |t: String| if t == scope_targets::COURSE { scope_targets::course(&study.course) } else { t };
            return Some(targets.into_iter().map(own).collect());
        }
        let deck = self.claim_deck(app, name);
        match memory {
            Some("deck") => {
                let target = scope(app).map_or_else(
                    || "deck:".to_string(),
                    |s| {
                        if s.kind == MemoryKind::Web { scope_targets::notes(&s.id) } else { format!("deck:{}", s.id) }
                    },
                );
                Some(vec![target])
            }
            Some("guide") => Some(vec![format!("deck:{}", deck.unwrap_or_default())]),
            _ => scope_targets::of(name, input, deck.as_deref(), web_in_view(app).as_deref()),
        }
    }
}

/// The connection a call is judged on: the one its run began on, with a ceiling no looser than its agent's.
fn judged_on(run: Option<&AiConnection>, agent: Option<&AiConnection>) -> Option<AiConnection> {
    match (run, agent) {
        (run, None) => run.cloned(),
        (None, agent) => agent.cloned(),
        (Some(run), Some(agent)) => {
            let mut on = run.clone();
            let more = &agent.ceiling;
            let mine = &mut on.ceiling;
            mine.write = tool_tiers::stricter(&mine.write, &more.write);
            mine.outward = tool_tiers::stricter(&mine.outward, &more.outward);
            mine.destructive = tool_tiers::stricter(&mine.destructive, &more.destructive);
            Some(on)
        }
    }
}

/// `scope()`: the memory scope now: the open deck's, its web's, or the web on show.
pub(crate) fn scope(app: &mut App) -> Option<MemoryScope> {
    let page = app.page();
    // On Prep, the web in view is the event's field.
    let field = if page == PageId::Prep {
        app.with(|prep: &mut Prep, _| prep.active().and_then(|e| e.web_id.clone()))
    } else {
        None
    };
    app.with(|webs: &mut Webs, app| {
        let web = field.or_else(|| webs.selected().map(|w| w.id.clone()));
        let builder = &app.builder;
        memory_scope::of(page_name(page), builder.deck_id.as_deref(), &builder.name, web.as_deref(), webs.library())
    })
}

/// The web a call that names none is about.
fn web_in_view(app: &mut App) -> Option<String> {
    let scoped = scope(app).filter(|s| s.kind == MemoryKind::Web).map(|s| s.id);
    scoped.or_else(|| app.with(|webs: &mut Webs, _| webs.selected().map(|w| w.id.clone())))
}

/// `Page.name`.
pub(super) fn page_name(page: PageId) -> &'static str {
    match page {
        PageId::Builder => "BUILDER",
        PageId::Decks => "DECKS",
        PageId::Siding => "SIDING",
        PageId::Format => "FORMAT",
        PageId::Prep => "PREP",
        PageId::Present => "PRESENT",
        PageId::Duel => "DUEL",
        PageId::World => "WORLD",
        PageId::Shootout => "SHOOTOUT",
        PageId::Mapper => "MAPPER",
        PageId::Settings => "SETTINGS",
    }
}

/// `describe`: what a tool is doing, while it does it.
pub(super) fn describe(name: &str, input: &Object) -> String {
    let string = |key: &str| tool_spec::string(input, key);
    let of = |key: &str, wrap: &dyn Fn(&str) -> String| string(key).map(wrap).unwrap_or_default();
    match name {
        "search_cards" => format!("Searching cards{}", of("query", &|q| format!(" for \u{201c}{q}\u{201d}"))),
        "new_deck" => format!("Building {}", string("name").unwrap_or("a deck")),
        "edit_deck" => "Editing the deck".into(),
        "resolve_cards" => "Reading the cards off the picture".into(),
        "watch_video" => "Watching the video with Gemini".into(),
        "context_status" => "Checking how full its memory is".into(),
        "banlist" => format!("Reading the banlist{}", of("date", &|d| format!(" of {d}"))),
        "recall" => format!("Remembering{}", of("query", &|q| format!(" \u{201c}{q}\u{201d}"))),
        "present_state" => "Reading the presentation".into(),
        "present_edit" => "Building the slides".into(),
        "present_view" => {
            let slide = tool_spec::element(input, "slide").map(neue_core::json::to_text).unwrap_or_default();
            format!("Looking at slide {}", slide.trim_matches('"'))
        }
        // A tool's name is small ASCII letters.
        name => format!("{}{}", kotlin::uppercase(&name[..1]), name[1..].replace('_', " ")),
    }
}

/// `consequence`: what a tool that deletes will do, for the card.
fn consequence(app: &mut App, spec: &ToolSpec, input: &Object) -> Result<(String, String), String> {
    let string = |key: &str| tool_spec::string(input, key);
    let deck = |app: &App| -> Result<String, String> {
        let id = string("deck_id").ok_or("NullPointerException")?;
        let stored = app.library.as_ref().map(|l| decks::by_id(l, id)).transpose().map_err(|why| why.to_string())?;
        Ok(stored.flatten().map_or_else(|| "this deck".to_string(), |s| s.entry.name))
    };
    let web = |app: &mut App| {
        app.with(|webs: &mut Webs, _| webs.library().by_id(string("web_id")).map(|w| (w.name.clone(), w.entries.len())))
    };
    let gone = "This cannot be undone.";
    Ok(match spec.name.as_str() {
        "delete_deck" => (
            format!("Delete \u{201c}{}\u{201d}?", deck(app)?),
            format!("It will be removed from the library for good. {gone}"),
        ),
        "delete_web" => {
            let (name, decks) = web(app).unwrap_or(("?".into(), 0));
            (
                format!("Delete the web \u{201c}{name}\u{201d}?"),
                format!("The web and its {decks} decks will be deleted. {gone}"),
            )
        }
        "remove_from_web" => {
            let from = web(app).map_or("the web".into(), |(name, _)| name);
            (
                format!("Remove \u{201c}{}\u{201d} from \u{201c}{from}\u{201d}?", deck(app)?),
                "The web's copy of the deck is deleted with it.".into(),
            )
        }
        "world_app" => {
            let slug = kotlin::lowercase(given(input, "slug").unwrap_or_default());
            let made = app.held::<Worlds>().and_then(|w| w.desk.apps.iter().find(|m| m.slug == slug));
            (
                format!("Delete the app \u{201c}{}\u{201d}?", made.map_or(slug, AppManifest::title)),
                format!("Its code, its earlier versions and everything kept in it go. {gone}"),
            )
        }
        name => (format!("{name}?"), spec.description.clone()),
    })
}

/// `asking`: what the person is asked before a change or a reach outside the app.
fn asking(app: &App, spec: &ToolSpec, input: &Object, tiers: &[ToolTier]) -> (String, String) {
    let name = &spec.name;
    let outward = tiers.contains(&ToolTier::Outward);
    let what = if outward && tool_tiers::runs_python(spec, Some(input)) {
        format!("This runs Python, a program on this computer that can reach the network ({name})")
    } else if outward && tiers.contains(&ToolTier::Write) {
        format!("This reaches outside the app and keeps what it brings ({name})")
    } else if outward {
        format!("This reaches outside the app ({name})")
    } else {
        format!("This changes something of yours ({name})")
    };
    (
        format!("Let {} go ahead? {}", super::name(app), describe(name, input)),
        format!("{what}. You asked to be asked first: Settings \u{203a} Ai."),
    )
}
