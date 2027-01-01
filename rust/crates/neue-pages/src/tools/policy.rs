//! Whether a call may be made, and what is written down of it (`AiHost.run`, `dispatch` and what they ask): the tiers the
//! person chose, a connection's ceiling, a crew's profile and an agent's claims, a mode's bars, and asking first.
//!
//! Kotlin suspends where this waits: [`Host::judge`] is asked again from where it stood ([`At`]).

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};

use crate::ai::AiState;
use crate::rules;
use neue_core::ai::ai_tools;
use neue_core::ai::asked::Asked;
use neue_core::ai::card_words::{self, Resolved};
use neue_core::ai::chat::{Activity, AiSession, MODE_AGENT, MODE_COURSE, MODE_DUEL, ToolUse};
use neue_core::ai::code::agent_recipe;
use neue_core::ai::crew::claim_scope;
use neue_core::ai::crew::crew_log;
use neue_core::ai::crew::knowledge_reach::KnowledgeReach;
use neue_core::ai::crew::review_targets;
use neue_core::ai::crew::run_profile::{self, RunProfile};
use neue_core::ai::crew::schedules;
use neue_core::ai::crew::scope_targets;
use neue_core::ai::crew::taint;
use neue_core::ai::goal_tools::GOAL;
use neue_core::ai::held::{held_now, limited};
use neue_core::ai::lab::lab_tools;
use neue_core::ai::learn_tools;
use neue_core::ai::lint::notice;
use neue_core::ai::memory::ai_memory::MemoryKind;
use neue_core::ai::memory::memory_scope::{self, MemoryScope};
use neue_core::ai::memory::quoted::{self, Passage, Record};
use neue_core::ai::memory::reflection;
use neue_core::ai::question_tools;
use neue_core::ai::questions::cards;
use neue_core::ai::questions::reading;
use neue_core::ai::report::book::reader_guide_tool;
use neue_core::ai::tool_spec::{self, ToolSpec};
use neue_core::ai::tool_tiers::{self, ALLOW, ASK, OFF, ToolTier};
use neue_core::ai::web::one_line;
use neue_core::ai::wire::open_ai_chat::BROKEN_ARGS;
use neue_core::ai::{ai_settings, asked_first};
use neue_core::json::{Element, Object};
use neue_core::kotlin;
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_core::sync::sha256;
use neue_core::world::apps::app_manifest::AppManifest;
use neue_store::decks;
use neue_store::secrets::Secrets;

use super::crews::{Agent, Before, BookWrite, Read, Waits, Wrote};
use super::opened::Opened;
use super::{Answer, Caller, Host, Step, Within, Worked, banlist, duel, learn, memory, read_from, world};
use crate::lint;
use crate::pages::duel::duels::Duels;
use crate::prep::Prep;
use crate::present::holder::Presentations;
use crate::shell::{App, PageId};
use crate::webs::Webs;
use crate::world::Worlds;
use neue_core::world::apps::app_codec;
use neue_core::world::desk::app_ref::is_slug;
use neue_core::world::world_codec::{LANG_PY, safe};

/// `Swarms.PREFIX` and `Swarms.DRAFTED`: a Heavy Swarm unit's conversation, and what it writes, as drafts alone.
pub(crate) const SWARM: &str = "swarm-";
const DRAFTED: [&str; 3] = ["playbook_write", "playbook_check", "reader_guide"];

/// `MoodTracker.finding`: tools whose answer is something found.
const FINDING: [&str; 5] = ["search_cards", "web_search", "ygopro_tournament_decks", "ygopro_player", "list_decks"];

/// Where the policy stands with a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum At {
    /// Nothing was asked yet.
    Start,
    /// The crew's root may go on.
    Budgeted,
    /// The person said yes: the answer is to what was asked, so it is judged again on what is now.
    Yes,
    /// It may be made; whether it may read the banlists again is not settled.
    Open,
    /// That was asked, and this is the answer.
    Lists(bool),
    /// It runs.
    Allowed,
}

/// What is next.
pub(super) enum Next {
    /// This.
    Step(Step),
    /// It waits.
    Wait(Waits<Step>),
    /// The person is asked; where it goes on at a yes, and at a no, which is the end of it when there is no such place.
    Ask(Asked, At, Option<At>),
}

/// What a call is about as the person is asked, to be held against what it is about once they have said (`stillAbout`).
struct About {
    targets: Option<Vec<String>>,
    deck: Option<String>,
    name: String,
    place: [Option<String>; 3],
    /// The files that it would run or can bring in, each with its print.
    runs: Vec<(String, String)>,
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
    /// Whether it came as far as its tool.
    runs: bool,
    /// What it was about when the person was asked.
    about: Option<About>,
    /// What it writes as that stood, and what had been read before, for what it puts there to say so.
    stood: Vec<read_from::Stood>,
    /// The guide's book as `reader_guide` read and left it, when that is reviewed.
    pub book: Option<BookWrite>,
}

/// The tools an agent's report comes back through: what the agent read from outside comes with it.
const REPORTS: [&str; 4] = ["agent_wait", "agent_inbox", "consult", "delegate"];

impl Judged {
    pub fn new(call: ToolUse, caller: Caller) -> Self {
        let caller = Caller { within: Within::default(), outside: Vec::new(), ..caller };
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
            runs: false,
            about: None,
            stood: Vec::new(),
            book: None,
        }
    }

    /// An agent of a crew that is no study.
    fn agent(&self) -> Option<&Agent> {
        self.caller.agent.as_ref().filter(|_| self.caller.study.is_none())
    }

    /// Whose write is under way, where it is one that a crew's review holds.
    pub(super) fn writes(&self) -> Option<Wrote<'_>> {
        self.writer().filter(|_| !self.before.is_empty())
    }

    /// Whose write it is in a crew's review: an agent's, or its root's.
    fn writer(&self) -> Option<Wrote<'_>> {
        self.agent().map(Wrote::Agent).or_else(|| self.root.as_deref().map(Wrote::Root))
    }
}

/// Across the table from the person, what is kept of a deck is read of its own seat's alone (`OF_A_DECK`): why `j` is refused, or
/// none, its deck named in it. Every other id is answered alike, or the answer would tell which is the person's.
fn its_own_deck(app: &App, j: &mut Judged) -> Option<&'static str> {
    let name = j.call.name.as_str();
    let duels = app.held::<Duels>().filter(|duels| duels.across(app))?;
    if name != "hand_odds" && !learn_tools::READING.contains(&name) {
        return None;
    }
    let seat = usize::try_from(app.settings().duel.ai_seat).ok();
    let own = seat.and_then(|seat| duels.game.as_ref()?.header.seats.get(seat)?.deck_id.clone());
    let named = tool_spec::string(&j.input, "deck_id").map(kotlin::trim).filter(|id| !id.is_empty());
    if named.is_some() && named != own.as_deref() {
        return Some("At this table you read your own seat's deck alone: omit deck_id.");
    }
    let Some(own) = own else {
        return Some("Your seat plays no saved deck, so there is nothing kept of it to read.");
    };
    // Said by its id: left out, hand_odds would read the builder's deck, which is mostly the person's.
    if named.is_none() {
        j.input.put("deck_id", Element::string(&own));
    }
    None
}

fn no(why: impl Into<String>) -> Next {
    Next::Step(Step::Over(Answer::fail(why)))
}

fn broken(name: &str) -> String {
    format!("The input for {name} arrived cut short or was not JSON. Send it again, whole.")
}

/// Whether a call changes or deletes something.
pub(super) fn writes(spec: &ToolSpec, input: &Object) -> bool {
    tool_tiers::tiers_of(spec, Some(input)).iter().any(|t| matches!(t, ToolTier::Write | ToolTier::Destructive))
}

fn given<'a>(input: &'a Object, key: &str) -> Option<&'a str> {
    tool_spec::string(input, key).map(kotlin::trim)
}

impl Host {
    /// `run(call)` up to its tool, from `at`.
    pub(super) fn judge(&mut self, app: &mut App, j: &mut Judged, at: At) -> Next {
        let name = j.call.name.clone();
        // What a run says of its deck's goals no conversation is offered: its own run is given it, and the tool looks at whose it is.
        let its_own = || Some(name.as_str()).filter(|n| *n == GOAL && j.caller.of.is_some()).and_then(ai_tools::named);
        let Some(spec) = self.tools(app).into_iter().find(|t| t.name == name).or_else(its_own) else {
            return no(format!("There is no tool {name} in this version of the app."));
        };
        match at {
            At::Start => {
                self.keeps_to_its_deck(app, j, spec);
                if let Some(why) = self.opened_meanwhile(app, j, spec) {
                    return no(why);
                }
                self.start(app, j, spec)
            }
            At::Budgeted => {
                self.show(app, j, spec);
                self.permit(app, j, spec)
            }
            At::Yes => {
                let judges = self.judges(app, j, spec);
                if judges.policy == OFF {
                    return no(judges.off_words(spec, &j.input));
                }
                if !self.still_about(app, j) {
                    return no(MOVED_ON);
                }
                if let Some(why) = changed_since(app, j) {
                    return no(why);
                }
                self.lists(app, j, spec)
            }
            At::Open => self.lists(app, j, spec),
            At::Lists(yes) => {
                j.caller.within.kept_lists = !yes || self.judges(app, j, spec).outside == OFF;
                Next::Step(Step::Judge(At::Allowed))
            }
            At::Allowed => {
                // Asked again as the tool is about to run: what was read meanwhile counts.
                if let Some(why) = self.after_outside(app, j) {
                    return no(why);
                }
                if let Err(why) = self.pictured(app, j) {
                    return Next::Step(Step::Replied(super::Reply::Threw(why)));
                }
                if let Some(needs) = &j.needs {
                    let deck = match &needs[..] {
                        [only] if name == "reader_guide" => only.strip_prefix("deck:"),
                        _ => None,
                    };
                    j.book = deck.map(|deck| BookWrite { deck: deck.into(), before: None, after: None });
                }
                if let Some(why) = self.in_a_world(app, j) {
                    return Next::Step(Step::Over(Answer::fail(why)));
                }
                if name == question_tools::HOLD {
                    self.question_of(app, j);
                }
                // What it would change is asked of the person first, where a plan stands; and what a rule refuses is kept with where it
                // comes from.
                if name == question_tools::HOLD || name == notice::DRAFT || lint::DOORS.contains(&&*name) {
                    j.caller.outside = self.told_by(app, j);
                }
                if name == GOAL {
                    // What this desk does not know the whole of may have read anything.
                    let of = j.writer().map(|by| match by {
                        Wrote::Agent(agent) => agent.crew.clone(),
                        Wrote::Root(crew) => crew.to_string(),
                    });
                    j.caller.within.read_outside = self.outside_of(app, j).is_some_and(|read| !read.is_empty())
                        || of.is_some_and(|of| !self.crews.records(&of));
                }
                j.caller.for_the_person = self.for_the_person(j);
                j.runs = true;
                let before = Opened::now(app);
                let step = self.dispatched(app, j);
                self.knows_what_it_opened(app, j, &before);
                Next::Step(step)
            }
        }
    }

    /// What a reviewed call may change, as it stands now, put down before it is changed: a write the app is ended in the middle of is in the
    /// review when it opens again.
    pub(super) fn pictured(&mut self, app: &mut App, j: &mut Judged) -> Result<(), String> {
        if let Some(needs) = &j.needs {
            let again = !j.before.is_empty();
            j.before = self.crews.snapshot(app, &j.call.name, needs)?;
            if let Some(by) = j.writes() {
                let (name, before) = (&j.call.name, &j.before);
                if again {
                    self.crews.writes_now(by, name, before)
                } else {
                    self.crews.begins_write(by, name, before)
                }?;
            }
        }
        let writes = ai_tools::named(&j.call.name).is_some_and(|spec| writes(spec, &j.input));
        if writes && !j.caller.lab {
            let claimed = self.claim_needs(app, &j.call.name, j);
            let resources = review_targets::resources(&j.call.name, &j.input, claimed);
            j.stood = read_from::stood(app, &resources, &self.told_by(app, j));
        }
        Ok(())
    }

    /// The deck `conversation`'s swarm is about, where it keeps to that one whatever is open: its id and its name.
    pub(crate) fn deck_kept_to(&self, app: &App, conversation: &str, agent: bool) -> Option<(String, String)> {
        let (deck, always) = self.crews.deck_of(conversation)?;
        if !(always || agent || self.is_aside()) {
            return None;
        }
        let name = learn::known_name(app, &deck).unwrap_or_else(|| "this deck".to_string());
        Some((deck, name))
    }

    /// A call of a swarm's is about the deck it was begun on: put in where it names none, or "open", which the person may have changed.
    fn keeps_to_its_deck(&self, app: &App, j: &mut Judged, spec: &ToolSpec) {
        let on = match (&j.caller.agent, &self.talk.session) {
            _ if j.caller.study.is_some() || j.caller.of.is_none() && j.caller.agent.is_none() => None,
            // A unit of a campaign's has its own.
            (Some(agent), _) if agent.unit.is_some() => None,
            (Some(agent), _) => self.deck_kept_to(app, &agent.crew, true),
            (None, Some(session)) => self.deck_kept_to(app, &session.id, false),
            (None, None) => None,
        };
        if let Some((deck, _)) = on.as_ref().filter(|_| !DECK_OF_ITS_OWN.contains(&spec.name.as_str())) {
            given_deck(spec, &mut j.input, deck);
        }
        j.caller.about = on;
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
        // A conversation read back once it is over: with the memory tools alone, out of sight, and whatever the panel is on by now.
        if let Some(back) = j.caller.read_back.clone() {
            if !reflection::TOOLS.contains(&name) {
                return no(reflection::refusal(name));
            }
            if j.input.get(BROKEN_ARGS).is_some() {
                return no(broken(name));
            }
            if let Some(why) = tool_spec::problem(spec, &j.input) {
                return no(why);
            }
            self.rooted(app, j, spec, &back.session.id);
            return self.permit(app, j, spec);
        }
        if self.is_aside()
            && let Some(why) = Self::beside(spec)
        {
            return no(why);
        }
        let mode = self.talk.session.as_ref().map(|s| s.mode.clone());
        // At the duel table only the table's tools answer, whatever list a command-line app was given. A study's calls are its own,
        // whatever conversation the panel is on.
        if mode.as_deref() == Some(MODE_DUEL) && j.caller.study.is_none() && !ai_tools::duel().iter().any(|t| t == name)
        {
            return no(format!("{name} is not used at the duel table."));
        }
        if j.input.get(BROKEN_ARGS).is_some() {
            return no(broken(name));
        }
        if let Some(why) = tool_spec::problem(spec, &j.input) {
            return no(why);
        }
        if mode.as_deref() == Some(MODE_DUEL)
            && j.caller.study.is_none()
            && let Some(why) = its_own_deck(app, j)
        {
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

    /// A call of a swarm's orchestrator that goes on outside the panel: why it is refused, or none. The screen is the person's, and the deck it
    /// means where it names none is its swarm's own, whatever they have open.
    fn beside(spec: &ToolSpec) -> Option<String> {
        if claim_scope::HEADLESS.contains(&spec.name.as_str()) {
            return Some(format!(
                "{} moves the screen, and the person has another conversation there: work without it, and name the deck by its deck_id.",
                spec.name
            ));
        }
        None
    }

    /// Whether what it asks of a tool and what it found are its own to know: at its own table either may name a card of its hand,
    /// which the log shows only where its thinking is shown. The answer's steps say no more than that it was done, then
    /// (`cameOf`).
    fn keeps_to_itself(&self, app: &mut App) -> bool {
        self.talk.session.as_ref().is_some_and(|s| s.mode == MODE_DUEL)
            && !app.settings().duel.ai_thinking
            && crate::pages::duel::seen_by_both(app).is_some()
    }

    /// Whether the conversation `caller` speaks in has read a scheduled run's report, its own or one it carries a summary of: what it writes waits for
    /// the person's Keep, as what a swarm's root writes does.
    fn read_a_report(&self, app: &App, caller: &Caller) -> bool {
        caller.speaks_in(&self.talk).is_some_and(|s| {
            schedules::is_run(s)
                || self.crews.outside_of(app, &s.id, crew_log::ROOT).iter().any(|read| read == schedules::REPORT)
        })
    }

    /// The panel told what runs, and a write of a profiled crew's root marked for its crew's review.
    fn show(&mut self, app: &mut App, j: &mut Judged, spec: &ToolSpec) {
        let nothing = Object::default();
        let asked = if self.keeps_to_itself(app) { &nothing } else { &j.input };
        let (line, tool) = (describe(&spec.name, asked), spec.name.clone());
        self.talk.worked.push(Worked::Began { tool, input: j.input.clone(), line: line.clone() });
        self.talk.working = Some(line);
        self.talk.tool = Some(spec.name.clone());
        j.shown = true;
        if let Some(id) = self.talk.session.as_ref().map(|s| s.id.clone()) {
            self.rooted(app, j, spec, &id);
        }
    }

    /// A call of the conversation called `id`: a write of a profiled crew's root is marked for its crew's review.
    fn rooted(&mut self, app: &mut App, j: &mut Judged, spec: &ToolSpec, id: &str) {
        if j.caller.operator.is_none()
            && !run_profile::PROOF_TOOLS.contains(&spec.name.as_str())
            && (self.crews.profile_of(id).is_some() || self.read_a_report(app, &j.caller))
            && writes(spec, &j.input)
        {
            let claimed = self.claim_needs(app, &spec.name, j);
            j.needs = Some(review_targets::resources(&spec.name, &j.input, claimed)).filter(|needs| !needs.is_empty());
        }
        j.root = Some(id.to_string());
    }

    /// An agent of a crew, in a context of its own: its role's tools alone, whatever the panel is doing.
    fn agents(&mut self, app: &mut App, j: &mut Judged, spec: &ToolSpec, agent: &Agent) -> Next {
        let (name, role) = (spec.name.as_str(), &agent.role);
        if !role.tools.contains(&spec.name) {
            return no(format!("{name} is not one of a {}'s tools.", role.name));
        }
        // One deck for the checks and the tool alike: a write naming none, or "open", is given the one it is judged on.
        match &agent.unit {
            Some(unit) => given_deck(spec, &mut j.input, unit.deck()),
            None => self.with_deck(app, name, j),
        }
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
            let open = j.caller.about.as_ref().map(|(id, _)| id).or(app.builder.deck_id.as_ref());
            if deck.is_some_and(|d| open.map(String::as_str) != Some(d)) {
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
        // One store a unit: a chapter is written on what is proven already, and a study of the deck writes no guide.
        let writes_a_chapter = agent.unit.as_ref().is_some_and(|unit| unit.chapter().is_some());
        if writes && swarm && (name == "reader_guide") != writes_a_chapter && name != "playbook_check" {
            return no(if writes_a_chapter {
                "This unit writes its chapter with reader_guide, and the playbook stays as it is. Say in your report what it lacks."
            } else {
                "This unit studies for the playbook: the guide's chapters are other units' work."
            });
        }
        // A draft claims nothing, and is the advisor's to judge: only another write is claimed and reviewed here.
        let needs = if writes && !swarm { self.claim_needs(app, name, j) } else { None };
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
        let name = spec.name.as_str();
        let judges = self.judges(app, j, spec);
        let Judges { policy, profile, prefs, on, .. } = &judges;
        if let Some(why) = profile.as_ref().and_then(|p| self.outside_profile(app, j, spec, p)) {
            return no(why);
        }
        // What can neither wait for a Keep nor be taken back is refused once this task has read outside the app.
        j.profiled = profile.is_some()
            || j.caller.agent.is_none() && j.caller.study.is_none() && self.read_a_report(app, &j.caller);
        if let Some(why) = self.after_outside(app, j) {
            return no(why);
        }
        if policy == OFF {
            return no(judges.off_words(spec, &j.input));
        }
        // A schedule shows its own whole card every time, never a shorter one before it.
        if policy != ASK || neue_core::ai::schedule_tools::names().iter().any(|t| t == name) {
            return Next::Step(Step::Judge(At::Open));
        }
        let input = &j.input;
        let (title, detail, whole) = if tool_tiers::deletes(spec, Some(input)) {
            match consequence(app, spec, input) {
                Ok((title, detail)) if NAMED.contains(&name) => (title, detail, None),
                Ok((title, detail)) => {
                    let said = self.said_of(app, j);
                    (title, card(None, &said.lines, &detail), said.whole.map(|all| card(None, &all, &detail)))
                }
                Err(why) => return Next::Step(Step::Replied(super::Reply::Threw(why))),
            }
        } else {
            let tiers = tool_tiers::asking(spec, Some(input), prefs, on.as_ref());
            self.question(app, spec, j, &tiers)
        };
        j.about = Some(self.about(app, j));
        self.put(j, (title, detail, whole), At::Yes, None)
    }

    /// The person asked, or whoever answers for an agent, which never takes the panel's card.
    fn put(
        &mut self,
        j: &Judged,
        (title, detail, whole): (String, String, Option<String>),
        yes: At,
        no: Option<At>,
    ) -> Next {
        let name = j.call.name.as_str();
        let Some(agent) = &j.caller.agent else {
            return Next::Ask(
                Asked::Confirm { title, detail, action: name.to_string(), whole: whole.unwrap_or_default() },
                yes,
                no,
            );
        };
        let mut asks = self.crews.ask(agent, name, &title, &detail);
        Next::Wait(Box::new(move |app| {
            asks(app).map(|why| match (why, no) {
                (None, _) => Step::Judge(yes),
                (Some(_), Some(no)) => Step::Judge(no),
                (Some(why), None) => Step::Over(Answer::fail(why)),
            })
        }))
    }

    /// What a call is judged by, on the settings as they are now.
    fn judges(&self, app: &App, j: &Judged, spec: &ToolSpec) -> Judges {
        let input = Some(&j.input);
        let studying = j.caller.study.is_some();
        let prefs = app.settings().ai.clone();
        // One read back goes by the connection it was held on, as its own request does.
        let ran = match &j.caller.read_back {
            Some(back) => prefs.connections.iter().find(|c| Some(&c.id) == back.session.connection.as_ref()),
            None => self.talk.run_connection.as_ref(),
        };
        let ran = ran.or_else(|| prefs.connection());
        // Each with its limit as it is now too, so one the person lowers while a run goes on holds from then.
        let ran = ran.map(|on| held_now(on, &prefs));
        let agents = j.caller.agent.as_ref().and_then(|a| a.connection.as_ref()).map(|on| held_now(on, &prefs));
        let on = match (ran, agents) {
            (Some(run), Some(agent)) => Some(limited(run, &agent.ceiling)),
            (run, agent) => run.or(agent),
        };
        let person = if !studying {
            tool_tiers::policy_for(spec, input, &prefs, on.as_ref())
        } else if tool_tiers::deletes(spec, input) && !prefs.always_allow {
            // A study is the person's own start, under its own guards: it asks before it deletes, as it always has.
            ASK.to_string()
        } else {
            ALLOW.to_string()
        };
        let crew = match &j.caller.agent {
            Some(agent) => Some(agent.crew.clone()),
            None if studying => None,
            None => j.caller.speaks_in(&self.talk).map(|s| s.id.clone()),
        };
        // Stricter than the person's settings, never looser. A proof the app computes is never a profile's to block.
        let proves = run_profile::PROOF_TOOLS.contains(&spec.name.as_str());
        let profile = crew.filter(|_| !proves).and_then(|crew| self.crews.profile_of(&crew));
        let stricter = |was: String, tier: ToolTier| match &profile {
            None => was,
            Some(p) => tool_tiers::stricter(&was, &p.policy(tier, &prefs, on.as_ref())),
        };
        let policy = tool_tiers::tiers_of(spec, input).into_iter().fold(person, stricter);
        let outward = tool_tiers::policy(ToolTier::Outward, &prefs, on.as_ref());
        let outside = stricter(outward, ToolTier::Outward);
        Judges { policy, outside, profile, prefs, on }
    }

    /// Where the outside is not allowed, a call judged to reach nothing reads what is kept here alone. A dated check whose lists
    /// are due may ask for them; at a no, or with nobody to ask, it reads the ones kept and says so.
    fn lists(&mut self, app: &mut App, j: &mut Judged, spec: &ToolSpec) -> Next {
        let own = j.caller.study.is_some() && j.caller.agent.is_none();
        let reaches = tool_tiers::tiers_of(spec, Some(&j.input)).contains(&ToolTier::Outward);
        let outside = self.judges(app, j, spec).outside;
        let kept = !own && !reaches && outside != ALLOW;
        if kept && outside == ASK && banlist::would_read(app, &spec.name, &j.input) {
            let words = self.question(app, spec, j, &[ToolTier::Outward]);
            return self.put(j, words, At::Lists(true), Some(At::Lists(false)));
        }
        j.caller.within.kept_lists = kept;
        Next::Step(Step::Judge(At::Allowed))
    }

    /// What whoever asks has read outside the app, as its crew wrote it down; none where nobody asks.
    fn outside_of(&self, app: &App, j: &Judged) -> Option<Vec<String>> {
        match (&j.caller.agent, j.caller.speaks_in(&self.talk)) {
            (Some(agent), _) => Some(self.crews.outside_of(app, &agent.crew, &agent.task)),
            (None, Some(session)) => Some(self.crews.outside_of(app, &session.id, crew_log::ROOT)),
            (None, None) => None,
        }
    }

    /// Whether this is the panel's own answer to a turn of the person's ([`Caller::for_the_person`]).
    fn for_the_person(&self, j: &Judged) -> bool {
        let Caller { agent, study, read_back, operator, lab, .. } = &j.caller;
        let another = agent.is_some() || study.is_some() || read_back.is_some() || operator.is_some() || *lab;
        !another && !j.profiled && self.talk.session.as_ref().is_some_and(cards::answers_the_person)
    }

    /// Which deck a held question is about: the run's to say, whatever the model did.
    fn question_of(&self, app: &App, j: &mut Judged) {
        let filled = |deck: &str| Some(deck.to_string()).filter(|deck| !kotlin::is_blank(deck));
        let crew = j
            .caller
            .agent
            .as_ref()
            .map(|a| a.crew.clone())
            .or_else(|| self.talk.session.as_ref().map(|s| s.id.clone()));
        let unit = j.caller.agent.as_ref().and_then(|a| a.unit.as_ref()).and_then(|unit| filled(unit.deck()));
        let study = j.caller.study.as_ref();
        let deck = unit
            .or_else(|| study.and_then(|study| filled(&study.deck)))
            // A crew started for one deck is about that one, whichever is opened meanwhile.
            .or_else(|| self.crews.profile_of(&crew?).and_then(|profile| profile.one_deck()))
            .or_else(|| self.claim_deck(app, question_tools::HOLD, j));
        j.input.put("deck_id", Element::string(deck.unwrap_or_default()));
    }

    /// What whoever asks a question read outside the app, for the person to be told beside it. A study reads a course and nothing else.
    fn told_by(&self, app: &App, j: &Judged) -> Vec<String> {
        let course = j.caller.study.as_ref().map(|study| vec![format!("the course {}", study.course)]);
        course.or_else(|| self.outside_of(app, j)).unwrap_or_default()
    }

    /// `ReadOutside`: what a task that read outside changes in a world marks it, and what every world shares is not its to write. Any
    /// other change is told the same of its caller, for what is kept of one that a rule refuses.
    fn in_a_world(&self, app: &mut App, j: &mut Judged) -> Option<String> {
        let name = j.call.name.as_str();
        if j.caller.study.is_some() || ai_tools::read_only().iter().any(|read| read == name) {
            return None;
        }
        let outside = self.outside_of(app, j)?;
        j.caller.within.read_outside = !outside.is_empty();
        j.caller.within.in_crew = j.caller.agent.is_some() || j.profiled;
        if !(world::CHANGES.contains(&name) || name == "world_new") {
            return None;
        }
        world::before(app, name, &j.input, j.caller.within)
    }

    /// `stillAbout`: what a call is about now: the deck or web it touches, the open deck, and what is open of the areas it works in.
    fn about(&self, app: &mut App, j: &Judged) -> About {
        let name = j.call.name.as_str();
        let targets = self.scope_targets(app, j, name);
        let on = |area: &str| {
            name == "run_action"
                || name != "world_new" && targets.as_ref().is_some_and(|all| all.iter().any(|t| t == area))
        };
        let world = app.held::<Worlds>().and_then(|w| Some(w.open.as_ref()?.id.clone()));
        let duel = app.held::<Duels>().and_then(|d| Some(d.game.as_ref()?.header.id.clone()));
        let shown = app.held::<Presentations>().and_then(|p| Some(p.open()?.id.clone()));
        let place = [
            world.filter(|_| on(scope_targets::WORLD)),
            duel.filter(|_| on(scope_targets::DUEL)),
            shown.filter(|_| on(scope_targets::PRESENT)),
        ];
        let runs = prints(app, j);
        About { targets, deck: app.builder.deck_id.clone(), name: app.builder.named(), place, runs }
    }

    /// Whether that is still what it was when the person was asked. A deck with no id yet that was saved meanwhile is the same.
    fn still_about(&self, app: &mut App, j: &Judged) -> bool {
        let Some(was) = &j.about else { return true };
        let now = self.about(app, j);
        if now.place != was.place {
            return false;
        }
        let acts = j.call.name == "run_action";
        let the = |deck: Option<&str>| Some(vec![format!("deck:{}", deck.unwrap_or_default())]);
        let opened = acts || was.targets.as_ref().is_some_and(|all| all.iter().any(|t| t == "deck:"));
        if was.deck.is_none() && opened {
            now.name == was.name && (now.targets == was.targets || now.targets == the(now.deck.as_deref()))
        } else {
            now.targets == was.targets && (!acts || now.deck == was.deck)
        }
    }

    /// `asking`: what the person is asked before a change or a reach outside the app.
    fn question(
        &self,
        app: &mut App,
        spec: &ToolSpec,
        j: &Judged,
        tiers: &[ToolTier],
    ) -> (String, String, Option<String>) {
        let deck =
            self.deck_asked(app, j).map(|name| format!(" The deck is \u{201c}{name}\u{201d}.")).unwrap_or_default();
        let (title, detail) = asking(app, spec, &j.input, tiers, &deck);
        // Nobody sees it at work, so its card says what it comes of, and what it would keep.
        let of = j.caller.read_back.as_ref().map(|back| read_back_of(&back.session));
        let said = self.said_of(app, j);
        let whole = said.whole.map(|all| card(of.as_deref(), &all, &detail));
        (title, card(of.as_deref(), &said.lines, &detail), whole)
    }

    /// What the card says that the call would do: made of the very input that runs once the person has said yes.
    fn said_of(&self, app: &mut App, j: &Judged) -> asked_first::Said {
        if self.keeps_to_itself(app) {
            let only = "What it is about stays its own: it may name a card of its hand.".to_string();
            return asked_first::Said { lines: vec![only], whole: None };
        }
        let app = &*app;
        let held = app.held::<AiState>().and_then(|ai| ai.secrets.as_ref()).map(Secrets::values).unwrap_or_default();
        let now = |key: &str| match key {
            ai_settings::FORMAT => Some(rules::played(app).label().to_string()),
            ai_settings::SEARCH_EFFECTS => Some(app.builder.prefs.search_effects.to_string()),
            _ => {
                let all = ai_settings::flatten(app.settings());
                all.into_iter().find(|(of, _)| of == key).map(|(_, is)| match is {
                    Element::Primitive { content, .. } => content,
                    is => neue_core::json::to_text(&is),
                })
            }
        };
        // As the change itself reads the words.
        let card = |words: &str| match card_words::resolve(words, &app.builder.cards) {
            Resolved::Found { card, count, explicit, .. } => Some((card.name.clone(), explicit.then_some(count))),
            Resolved::Unknown { .. } => None,
        };
        let mut said = asked_first::said(&j.call.name, &j.input, &held, &asked_first::Here { now: &now, card: &card });
        if let Some(path) = file_of(j) {
            let text = app.held::<Worlds>().and_then(|w| w.peek(&path));
            let long = text.as_ref().map(|text| format!("The file now: {} characters", kotlin::length(text)));
            said.lines.push(long.unwrap_or_else(|| "The file now: not there, or not one that can be read".to_string()));
            // The yes is to what it holds, so that is there to be read.
            if let Some(text) = text {
                said.whole.get_or_insert_with(|| said.lines.clone()).push(asked_first::file(&text, &held));
            }
        }
        // Of an app of Ai's the same, where there is one by now.
        if let Some(text) = app_of(j).and_then(|path| app.held::<Worlds>()?.peek(&path)) {
            said.lines.push(format!("The app now: {} characters", kotlin::length(&text)));
            said.whole.get_or_insert_with(|| said.lines.clone()).push(asked_first::file(&text, &held));
        }
        let beside = brings_in(app, j);
        if !beside.is_empty() {
            let line = format!("It can bring in: {}", reading::quote(&beside.join(", "), 300));
            said.whole.iter_mut().chain([&mut said.lines]).for_each(|lines| lines.push(line.clone()));
        }
        said
    }

    /// `deckAsked`: the deck a change is about, by name: the call names none and it is the open one, or it names it.
    fn deck_asked(&self, app: &mut App, j: &Judged) -> Option<String> {
        let targets = self.scope_targets(app, j, &j.call.name)?;
        let [only] = &targets[..] else { return None };
        let id = only.strip_prefix("deck:")?;
        if id.is_empty() || app.builder.deck_id.as_deref() == Some(id) {
            return Some(app.builder.named());
        }
        Some(decks::by_id(app.library.as_deref()?, id).ok()??.entry.named())
    }

    /// `outsideRefusal`: why a task of a crew under a profile that read from outside the app may not do this at all.
    fn after_outside(&self, app: &App, j: &Judged) -> Option<String> {
        let name = j.call.name.as_str();
        if !j.profiled || !review_targets::NOT_AFTER_OUTSIDE.contains(&name) {
            return None;
        }
        let outside = self.outside_of(app, j)?;
        review_targets::outside_refusal(name, &outside)
    }

    /// What a crew's profile refuses whatever its tiers say.
    fn outside_profile(&self, app: &mut App, j: &Judged, spec: &ToolSpec, profile: &RunProfile) -> Option<String> {
        let name = spec.name.as_str();
        // A tool that reads outside by its name; and one that does for what it is asked, or for what it would read now.
        let reads = |app: &mut App| {
            memory::reads_outside(name, &j.input)
                || duel::reads_outside(app, name)
                || world::reads_outside(app, name, &j.input)
        };
        if profile.bars_outside(name) || profile.inside_only && reads(app) {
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

    /// What is written down once a tool has answered, and what is said in its answer's place when that could not be.
    pub(super) fn finish(&mut self, app: &mut App, j: &Judged, answer: Answer) -> Answer {
        let mut answer = self.gives(app, answer);
        if !answer.is_error {
            if let Err(why) = read_from::marks(app, &j.stood) {
                answer.content.push_str(&format!(
                    "\n\n(What was read outside the app before this was written could not be kept beside it: {why})"
                ));
            }
            let conversation = j.agent().map(|agent| agent.crew.as_str()).or(j.root.as_deref()).unwrap_or_default();
            let given = self.reach(app, &j.call.name, j, conversation).filter(|_| !j.caller.lab);
            let marked = given.map(|reach| read_from::words(app, &reach, Some(&answer.content)));
            answer.content.insert_str(0, &marked.unwrap_or_default());
        }
        let mut answer = match self.written_down(app, j, &answer) {
            Ok(waits) if waits.is_empty() => answer,
            Ok(waits) => Answer { content: waits + &answer.content, ..answer },
            Err(why) => Answer::fail(why),
        };
        // A crew's root is told that Claude wrote to it, as an agent is of any note.
        if let Some(root) = j.root.as_ref().filter(|_| j.caller.operator.is_none()) {
            answer.content.push_str(&self.crews.claudes_note(root));
        }
        answer
    }

    /// What the answer is to say of a write it gave that waits for the person, or nothing; the failure is said in its place.
    fn written_down(&mut self, app: &mut App, j: &Judged, answer: &Answer) -> Result<String, String> {
        let name = j.call.name.as_str();
        if j.shown {
            self.talk.working = None;
            self.talk.tool = None;
            let failed = answer.is_error;
            let summary = match self.keeps_to_itself(app) {
                true if failed => "Not done".to_string(),
                true => "Done".to_string(),
                false => answer.summary.clone(),
            };
            self.talk.worked.push(Worked::Ended { summary, failed });
            self.talk.found |= !answer.is_error && FINDING.contains(&name) && !answer.summary.starts_with("No ");
            if self.talk.own_loop {
                let (name, summary) = (name.to_string(), answer.summary.clone());
                self.talk.activity.push(Activity { name, summary, is_error: answer.is_error });
            }
        }
        // A program's output is outside words whether or not it ended well.
        let outside =
            j.runs && (answer.outside || duel::reads_outside(app, name) || world::reads_outside(app, name, &j.input));
        if name == "world_new" && !answer.is_error && j.caller.within.read_outside {
            world::made(app, &j.input);
        }
        if let Some(by) = j.writes().filter(|_| answer.is_error) {
            self.crews.failed(by);
        }
        if answer.is_error && !outside {
            return Ok(String::new());
        }
        // What was read is not handed on when that it was cannot be kept.
        let unkept = |why: String| format!("{name} failed: what it read could not be written down. {why}");
        let undone = |why: String| {
            format!(
                "{name} was done, but could not be put in the swarm's review, so the person will not find it there: {why} Say so in your report. It said: {}",
                answer.content
            )
        };
        // What was read from outside, the reports read of agents that did, and knowledge a tainted write waits in: each
        // taints what is written after it.
        let read = if outside || taint::reads_outside(name) {
            Some(Read::Outside(taint::source(name, &j.input)))
        } else if name == "reader_guide" && given(&j.input, "action") == Some(reader_guide_tool::RESTORE) {
            // Nobody knows any more who wrote what a chapter was, nor what they had read.
            Some(Read::Outside("an earlier version of a chapter, whoever wrote it".to_string()))
        } else if REPORTS.contains(&name) {
            Some(Read::Reports)
        } else {
            None
        };
        let (by, crew, task) = match (j.agent(), &j.root) {
            (Some(agent), _) => (Wrote::Agent(agent), agent.crew.as_str(), agent.task.as_str()),
            (None, Some(root)) => (Wrote::Root(root), root.as_str(), crew_log::ROOT),
            (None, None) => return Ok(String::new()),
        };
        let knowledge = if answer.is_error { None } else { self.reach(app, name, j, crew).map(Read::Knowledge) };
        // What Claude's own call reads goes to Claude, never into the panel's conversation.
        let into = j.agent().is_some() || j.caller.operator.is_none();
        let reads = read.iter().chain(&knowledge).filter(|_| into);
        let read: Result<String, String> = reads.map(|read| self.crews.read(crew, task, read)).collect();
        if answer.is_error || j.before.is_empty() {
            return read.map_err(unkept);
        }
        // What was written is put in the review all the same, or nobody could take it back.
        let (summary, before, book) = (&answer.summary, &j.before, j.book.as_ref());
        match read {
            Ok(waits) => self.crews.wrote(app, by, name, summary, before, book).map(|()| waits).map_err(undone),
            Err(why) => {
                self.crews.wrote_unsure(app, by, name, summary, before, book).map_err(undone)?;
                Err(format!(
                    "{name} was done, and waits in the swarm's review for the person, but what it read could not be written down, so it is not given here: {why} Say so in your report."
                ))
            }
        }
    }

    /// What is given of what a search of the conversations found, by what this device knows of what each had read: what came from outside the app
    /// where it is asked for, and how much of it there is where it is not. The answer is marked by what it gives.
    fn gives(&self, app: &App, answer: Answer) -> Answer {
        let Some(found) = &answer.found else { return answer };
        let record = |id: &str| Record {
            whole: self.crews.records(id),
            sources: self.crews.outside_of(app, id, crew_log::ROOT),
        };
        let held: RefCell<HashMap<String, Record>> = RefCell::default();
        let outside = |(id, passage, _): &(String, Passage, String)| {
            let of = found.sessions.iter().find(|s| s.id == *id).filter(|_| found.own.as_ref() != Some(id));
            of.is_some_and(|session| {
                let mut held = held.borrow_mut();
                let known = held.entry(id.clone()).or_insert_with(|| record(id));
                quoted::is_outside(session, std::slice::from_ref(passage), known)
            })
        };
        let (given, left) = quoted::given(&found.passages, found.limit, found.outside, &outside);
        let mut lines: Vec<&str> = given.iter().map(|at| found.passages[*at].2.as_str()).collect();
        let out = quoted::left_out(left, !given.is_empty());
        lines.extend(Some(out.as_str()).filter(|out| !out.is_empty()));
        // What the tool says where there is nothing stays.
        let content = if lines.is_empty() { answer.content.clone() } else { lines.join("\n") };
        let marked = given.iter().any(|at| outside(&found.passages[*at]));
        Answer { content, outside: answer.outside || marked, found: None, ..answer }
    }

    /// What of Ai's knowledge a tool gave, or none: a deck not named may be the conversation's, the builder's or the
    /// one Ai plays, a swarm unit's any.
    fn reach(&self, app: &mut App, name: &str, j: &Judged, conversation: &str) -> Option<KnowledgeReach> {
        let pinned = self.talk.session.as_ref().filter(|s| s.pins_guide()).and_then(|s| s.deck_id.clone());
        let mode = self.talk.session.as_ref().map(|s| s.mode.as_str());
        let at_table = learn::deck_in_view(app, mode == Some(MODE_DUEL));
        let mut decks: BTreeSet<String> =
            pinned.into_iter().chain(app.builder.deck_id.clone()).chain(at_table).collect();
        let about = j.caller.about.as_ref();
        decks.extend(about.map(|(id, _)| id.clone()));
        if conversation.starts_with(SWARM) {
            decks.clear();
        }
        let web = scope_on(app, about).filter(|s| s.kind == MemoryKind::Web).map(|s| s.id);
        KnowledgeReach::of(name, &j.input, &decks, web.as_deref())
    }

    // ---- what a call touches ---------------------------------------------------------------------------------------

    /// `claimNeeds`: what a write needs a claim on. The memory tool's "deck" is the web's notes for a deck in a web.
    fn claim_needs(&self, app: &mut App, name: &str, j: &Judged) -> Option<Vec<String>> {
        let (input, on) = (&j.input, j.caller.about.as_ref());
        if name == "memory" && given(input, "scope") == Some("deck") {
            let scope = scope_on(app, on)?;
            let kind = if scope.kind == MemoryKind::Web { "web" } else { "notes" };
            return Some(vec![format!("{kind}:{}", scope.id)]);
        }
        let web = web_in_view(app, on);
        let world = app.held::<Worlds>().and_then(|w| Some(w.open.as_ref()?.id.clone()));
        claim_scope::needed(name, input, self.claim_deck(app, name, j).as_deref(), web.as_deref(), world.as_deref())
    }

    /// `claimDeck`: the deck a call is about: the one a run writes the guide of, for the tools that write it.
    fn claim_deck(&self, app: &App, name: &str, j: &Judged) -> Option<String> {
        if let Some((deck, _)) = &j.caller.about {
            return Some(deck.clone());
        }
        let pinned = self.talk.session.as_ref().filter(|s| s.pins_guide()).filter(|s| {
            neue_core::ai::chat::DECK_MODES.contains(&s.mode.as_str())
                || matches!(name, "reader_guide" | "memory" | "session_report")
        });
        pinned.and_then(|s| s.deck_id.clone()).or_else(|| app.builder.deck_id.clone())
    }

    /// `withDeck`: the deck a write is judged on, put in where it names none or the open one.
    fn with_deck(&self, app: &App, name: &str, j: &mut Judged) {
        let named = given(&j.input, "deck_id").is_some_and(|d| !d.is_empty() && d != "open");
        if claim_scope::DECK_WRITES.contains(&name)
            && !named
            && let Some(deck) = self.claim_deck(app, name, j)
        {
            j.input.put("deck_id", Element::string(deck));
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
        let deck = self.claim_deck(app, name, j);
        match memory {
            Some("deck") => {
                let target = scope_on(app, j.caller.about.as_ref()).map_or_else(
                    || "deck:".to_string(),
                    |s| {
                        if s.kind == MemoryKind::Web { scope_targets::notes(&s.id) } else { format!("deck:{}", s.id) }
                    },
                );
                Some(vec![target])
            }
            Some("guide") => Some(vec![format!("deck:{}", deck.unwrap_or_default())]),
            _ => scope_targets::of(name, input, deck.as_deref(), web_in_view(app, j.caller.about.as_ref()).as_deref()),
        }
    }
}

/// A unit's deck put in wherever a tool takes one and was named none, or the open one: it studies one deck all night, whatever
/// the person opens meanwhile.
fn given_deck(spec: &ToolSpec, input: &mut Object, deck: &str) {
    let takes = matches!(spec.schema.get("properties"), Some(Element::Object(of)) if of.get("deck_id").is_some());
    if takes && given(input, "deck_id").is_none_or(|d| d.is_empty() || d == "open") {
        input.put("deck_id", Element::string(deck));
    }
}

/// The tools whose deck, where none is named, is another than the open one: the event's, a seat's at the table, a new show's.
const DECK_OF_ITS_OWN: &[&str] = &[
    "set_event",
    "log_game",
    "matchup_matrix",
    "expected_winrate",
    "present_edit",
    "duel_setup",
    "duel_combo",
    "duel_opponent",
];

/// What a call is judged by.
struct Judges {
    /// Whether it may be made: the strictest of its tiers, the crew's profile among them.
    policy: String,
    /// Whether it may reach outside the app at all.
    outside: String,
    /// The profile of the crew it runs in.
    profile: Option<RunProfile>,
    prefs: AiPrefs,
    /// The connection it is judged on: the one its run began on, with a ceiling no looser than its agent's.
    on: Option<AiConnection>,
}

impl Judges {
    fn off_words(&self, spec: &ToolSpec, input: &Object) -> String {
        tool_tiers::off_words(spec, Some(&self.prefs), self.on.as_ref(), Some(input))
    }
}

/// The file of the open world that `j` would run by its name, as the run itself opens it: a name may be written in more ways than one.
fn file_of(j: &Judged) -> Option<String> {
    let path =
        tool_spec::string(&j.input, "path").filter(|path| j.call.name == "world_run" && !kotlin::is_blank(path))?;
    Some(safe(path).unwrap_or_else(|| kotlin::trim(path).to_string()))
}

/// The code of the app of Ai's that `j` is about, as the tool itself finds it.
fn app_of(j: &Judged) -> Option<String> {
    let slug = tool_spec::string(&j.input, "slug").filter(|_| j.call.name == "world_app")?;
    Some(kotlin::lowercase(kotlin::trim(slug))).filter(|slug| is_slug(slug)).map(|slug| app_codec::code_path(&slug))
}

/// Whether what `j` would run is a script of Python, as the run itself tells.
fn is_python(j: &Judged) -> bool {
    match file_of(j) {
        Some(path) => is_py(&path),
        None => j.call.name == "world_run" && tool_spec::string(&j.input, "lang") == Some(LANG_PY),
    }
}

fn is_py(path: &str) -> bool {
    tool_tiers::runs_in(path) == Some(LANG_PY)
}

/// The files of the open world that what `j` would run can bring in: Python's own, for a script of Python.
fn brings_in(app: &App, j: &Judged) -> Vec<String> {
    let Some(w) = app.held::<Worlds>().filter(|_| is_python(j)) else { return Vec::new() };
    let own = file_of(j);
    w.files.iter().filter(|other| is_py(other) && Some(*other) != own.as_ref()).cloned().collect()
}

/// The files that `j` would run and those it can bring in, each with the print of what it holds. The last are read by Python itself, a moment after this
/// was looked at.
fn prints(app: &App, j: &Judged) -> Vec<(String, String)> {
    let one = |path: String| {
        let print = app.held::<Worlds>().and_then(|w| w.peek(&path)).map(|text| sha256::hex_text(&text));
        (path, print.unwrap_or_default())
    };
    file_of(j).or_else(|| app_of(j)).into_iter().chain(brings_in(app, j)).map(one).collect()
}

/// Why a yes to running something no longer counts: a file of it is not what it was when the person was asked.
fn changed_since(app: &App, j: &Judged) -> Option<String> {
    let (was, now) = (&j.about.as_ref()?.runs, prints(app, j));
    let other = |a: &[(String, String)], b: &[(String, String)]| a.iter().find(|file| !b.contains(file)).cloned();
    let (path, _) = other(&now, was).or_else(|| other(was, &now))?;
    Some(format!("{} changed since this was asked. Ask again.", reading::quote(&path, 160)))
}

/// A card's words: what it comes of, what it would do a line each, and what the person allowed.
fn card(of: Option<&str>, lines: &[String], detail: &str) -> String {
    of.into_iter().chain(lines.iter().map(String::as_str)).chain([detail]).collect::<Vec<_>>().join("\n")
}

/// What Ai is told when another deck or web came into view while the person was asked: their yes was to the one before.
const MOVED_ON: &str = "Another deck, web, world, presentation or duel was opened while the person was asked, so this was not done: look at what is open now, and ask again if it is still wanted.";

/// `scope()`: the memory scope now: the open deck's, its web's, or the web on show; on Present, the deck the open talk is of.
pub(crate) fn scope(app: &mut App) -> Option<MemoryScope> {
    let page = app.page();
    // On Prep, the web in view is the event's field.
    let field = if page == PageId::Prep {
        app.with(|prep: &mut Prep, _| prep.active().and_then(|e| e.web_id.clone()))
    } else {
        None
    };
    let open = app.held::<Presentations>().filter(|_| page == PageId::Present).and_then(Presentations::open);
    let told =
        open.and_then(|p| p.deck.as_ref()).and_then(|deck| Some((deck.deck_id.clone()?, one_line::joined(&deck.name))));
    app.with(|webs: &mut Webs, app| {
        let web = field.or_else(|| webs.selected().map(|w| w.id.clone()));
        let builder = &app.builder;
        let open = builder.named();
        let (deck, name) = match &told {
            Some((deck, name)) => (Some(deck.as_str()), name.as_str()),
            None => (builder.deck_id.as_deref(), open.as_str()),
        };
        memory_scope::of(page_name(page), deck, name, web.as_deref(), webs.library())
    })
}

/// [`scope`] of a swarm's call: the deck it is `on`, or its web, whatever page is open; else as things stand.
pub(crate) fn scope_on(app: &mut App, on: Option<&(String, String)>) -> Option<MemoryScope> {
    let Some((deck, name)) = on else { return scope(app) };
    app.with(|webs: &mut Webs, _| {
        memory_scope::of(page_name(PageId::Builder), Some(deck.as_str()), name, None, webs.library())
    })
}

/// The web a call that names none is about.
pub(super) fn web_in_view(app: &mut App, on: Option<&(String, String)>) -> Option<String> {
    if on.is_some() {
        return scope_on(app, on).filter(|s| s.kind == MemoryKind::Web).map(|s| s.id);
    }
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

/// The tools that delete whose card says by itself what goes.
const NAMED: [&str; 4] = ["delete_deck", "delete_web", "remove_from_web", "world_app"];

/// The most of a name on such a card.
const NAME: usize = 160;

/// `consequence`: what a tool that deletes will do, for the card.
fn consequence(app: &mut App, spec: &ToolSpec, input: &Object) -> Result<(String, String), String> {
    let string = |key: &str| tool_spec::string(input, key);
    // Its own marks made single: no name ends the quotation and goes on as the card's own words.
    let name = |of: &str| reading::quote(of, NAME);
    let deck = |app: &App| -> Result<String, String> {
        let id = string("deck_id").ok_or("NullPointerException")?;
        let stored = app.library.as_deref().map(|l| decks::by_id(l, id)).transpose().map_err(|why| why.to_string())?;
        Ok(stored.flatten().map_or_else(|| name("this deck"), |s| name(&s.entry.named())))
    };
    let web = |app: &mut App| {
        app.with(|webs: &mut Webs, _| {
            webs.library().by_id(string("web_id")).map(|w| (name(&w.named()), w.entries.len()))
        })
    };
    let gone = "This cannot be undone.";
    Ok(match spec.name.as_str() {
        "delete_deck" => {
            (format!("Delete {}?", deck(app)?), format!("It will be removed from the library for good. {gone}"))
        }
        "delete_web" => {
            let (name, decks) = web(app).unwrap_or((name("?"), 0));
            (format!("Delete the web {name}?"), format!("The web and its {decks} decks will be deleted. {gone}"))
        }
        "remove_from_web" => {
            let from = web(app).map_or_else(|| name("the web"), |(name, _)| name);
            (format!("Remove {} from {from}?", deck(app)?), "The web's copy of the deck is deleted with it.".into())
        }
        "world_app" => {
            let slug = kotlin::lowercase(given(input, "slug").unwrap_or_default());
            let made = app.held::<Worlds>().and_then(|w| w.desk.apps.iter().find(|m| m.slug == slug));
            (
                format!("Delete the app {}?", name(&made.map_or(slug, AppManifest::title))),
                format!("Its code, its earlier versions and everything kept in it go. {gone}"),
            )
        }
        name => (format!("{name}?"), spec.description.clone()),
    })
}

/// What a card of a conversation read back says first: which it was.
fn read_back_of(session: &AiSession) -> String {
    let title = one_line::joined(&session.title);
    let of = if kotlin::is_blank(&title) { String::new() } else { format!(", \u{201c}{title}\u{201d}") };
    format!("This comes of the chat you left{of}, read back once it was over.")
}

fn asking(app: &App, spec: &ToolSpec, input: &Object, tiers: &[ToolTier], deck: &str) -> (String, String) {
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
        format!("{what}.{deck} You asked to be asked first: Settings \u{203a} Assistant \u{203a} Permissions."),
    )
}
