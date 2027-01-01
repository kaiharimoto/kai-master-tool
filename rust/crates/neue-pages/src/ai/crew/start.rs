//! A crew started by the person (`CrewStart.kt`): what to do, a preset to start from, the budget, who orchestrates and what
//! each agent runs on, read by core's `CrewForm`. What a crew may do and spend is set here and nowhere else, and only the
//! person's press on Start begins one. What each route comes to is read by whoever runs the crews, away from the window; the
//! dialog stays, with its brief, until the crew has begun.

use crate::effects;
use neue_core::ai::crew::crew_form::{self, Fields, OFFERED};
use neue_core::ai::crew::routes::{self, CUSTOM, ROLES, Resolved};
use neue_core::ai::crew::run_profile::{CLOCK, DOLLARS, FREE_HAND, LOOK_ONLY, OVERNIGHT, PLAN, RunProfile, STUDY};
use neue_core::ai::drafts::Draft;
use neue_core::ai::providers::model_names;
use neue_core::ai::providers::prices;
use neue_core::ai::providers::providers;
use neue_core::ai::tool_tiers::{ALLOW, ASK, OFF};
use neue_core::ai::usage::dollars;
use neue_core::duel::effects::fx_asks;
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config, Map};
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_core::stored::generated::{AiConnection, RoutePrefs};
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{INFINITY, Modifier, Node};
use neue_kit::press::Press;

use super::route;
use crate::ai::AiState;
use crate::ai::context::{form, labelled};
use crate::ai::crews::{self, Routed};
use crate::ai::hands;
use crate::ai::offered::Offered;
use crate::ai::quick;
use crate::desk::Input;
use crate::drafts;
use crate::parts::{self, Writing, Wrote, figures};
use crate::shell::{After, App, Dialog, Drawn, Field};
use crate::webs::Webs;
use crate::work::{Came, Work};

const CANCEL: &str = "ai:start:cancel";
const START: &str = "ai:start:start";
const BRIEF: &str = "ai:start:brief";
const MINUTES: &str = "ai:start:minutes";
const SPENDS: &str = "ai:start:dollars";
const CARDS: &str = "ai:start:cards";
const AGENTS: &str = "ai:start:agents";
/// What a preset, a kind of budget and a choice about effects begin with, then its place.
const PRESET: &str = "ai:start:preset:";
const KIND: &str = "ai:start:kind:";
const EFFECTS: &str = "ai:start:effects:";
/// The same of nothing from outside: on, then off.
const INSIDE: &str = "ai:start:inside:";
const AWAKE: &str = "ai:start:awake:";
const KEEP_AWAKE: &str = "Keep this computer awake";

const KINDS: [&str; 3] = [CLOCK, DOLLARS, PLAN];
const POLICIES: [&str; 3] = [ALLOW, ASK, OFF];

/// A crew Ai proposed (`CrewProposal`): what the dialog opens on, and nothing more.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Proposal {
    /// What it should do.
    pub brief: String,
    /// The preset it would start from.
    pub preset: String,
    /// Its minutes.
    pub minutes: Option<i32>,
    /// Its dollars.
    pub dollars: Option<f64>,
}

struct Start {
    proposed: bool,
    brief: String,
    /// What to do as Ai proposed it, or nothing.
    began: String,
    preset: &'static str,
    kind: &'static str,
    minutes: String,
    /// The minutes kept for Overnight from its last start.
    night: Option<i32>,
    dollars: String,
    effects: &'static str,
    cards: String,
    /// Nothing from outside the app: the person's alone, never a preset's or a proposal's.
    inside: bool,
    /// This computer kept awake while a swarm works: this computer's own choice, taken at Start and no part of the profile.
    awake: bool,
    /// The orchestrator's model's id as it is typed, and what it was when it was last looked at.
    typed: String,
    on: String,
    offered: Offered,
    writing: Option<Writing>,
    /// What each kind of agent came to when a crew was last begun, by the preset.
    seen: routes::Seen,
    /// The routes as whoever runs the crews resolved them, for the settings they were read under; none until they have come.
    routed: Option<Routed>,
    read_for: Option<Under>,
    reading: Option<Work<Option<Routed>>>,
    /// The start under way, and why the last one began nothing.
    starting: Option<Work<Result<(), String>>>,
    refused: Option<String>,
}

/// The settings a route is resolved by.
type Under = (Option<AiConnection>, RoutePrefs, Vec<(String, String)>);

fn under(app: &App) -> Under {
    let ai = &app.settings().ai;
    (ai.connection().cloned(), ai.routes.clone(), ai.route_connections.0.clone())
}

/// `RemoteDesk.lastMinutes(ai)`'s, for Overnight: its minutes as it was last started, from the desk or the phone.
fn kept_night(app: &App) -> Option<i32> {
    let bytes = app.folder.as_ref()?.read("ai/run/start-minutes.json").ok()?;
    let all: Map<String, i32> = kotlinx::decode(&String::from_utf8(bytes).ok()?, &Config::DEFAULT).ok()?;
    all.0.into_iter().find(|(name, _)| name == OVERNIGHT).map(|(_, minutes)| minutes)
}

/// What is half written here is kept by what Ai proposed, or by nothing.
fn kept_by(began: &str) -> String {
    format!("crew|{began}")
}

/// The dialog opened, on what Ai proposed where it did.
pub fn open(app: &mut App, proposal: Option<Proposal>) {
    route::afresh(app);
    let proposed = proposal.is_some();
    let p = proposal.unwrap_or_default();
    let preset = OFFERED.iter().copied().find(|id| *id == p.preset).unwrap_or(LOOK_ONLY);
    let seen = app.folder.as_ref().and_then(|root| root.read(&format!("ai/{}", routes::SEEN_PATH)).ok());
    let model = app.settings().ai.connection().map(|c| c.model.clone()).unwrap_or_default();
    // The time the person gave their last night, which Overnight begins on again.
    let night = kept_night(app);
    // What was being written for the same crew as the app was ended.
    let brief = drafts::take(app, &kept_by(&p.brief)).map_or_else(|| p.brief.clone(), |had| had.over(BRIEF, &p.brief));
    app.open_dialog(Start {
        proposed,
        began: p.brief,
        brief,
        preset,
        kind: if p.dollars.is_some() && p.minutes.is_none() { DOLLARS } else { CLOCK },
        minutes: p.minutes.map_or_else(|| crew_form::chosen("", preset, preset, night), |m| m.to_string()),
        dollars: p.dollars.map_or_else(|| "2".to_string(), dollars::typed_sum),
        night,
        effects: ASK,
        cards: String::new(),
        inside: false,
        awake: crews::engine(app).is_some_and(|engine| engine.keeps_awake()),
        typed: model.clone(),
        on: model,
        offered: Offered::default(),
        writing: None,
        seen: routes::read_seen(seen.and_then(|text| String::from_utf8(text).ok()).as_deref()),
        routed: None,
        read_for: None,
        reading: None,
        starting: None,
        refused: None,
    });
}

fn preset_name(id: &str) -> &'static str {
    match id {
        STUDY => "Study this deck",
        FREE_HAND => "Free hand",
        OVERNIGHT => "Overnight",
        _ => "Look only",
    }
}

fn preset_words(id: &str) -> String {
    let words = match id {
        STUDY => {
            "Writes about the open deck and reaches the web; a change to another deck or web is refused. Deletes nothing."
        }
        FREE_HAND => "Writes and reaches the web anywhere; asks before deleting.",
        OVERNIGHT => {
            "Runs unattended for hours. Where it would need you it makes its own assumption and says it in its report. It \
             resumes after a restart, never deletes, and every write it makes waits in the review for your Keep or Undo. \
             Minutes only."
        }
        _ => "Reads the app and nothing else.",
    };
    let permissions = crate::places::to(SettingsTopic::Permissions, None, "Ai");
    format!("{words} Never more than {permissions} allows.")
}

fn kind_name(kind: &str) -> &'static str {
    match kind {
        CLOCK => "Minutes",
        DOLLARS => "Dollars",
        _ => "Plan's week",
    }
}

fn effects_name(policy: &str) -> &'static str {
    match policy {
        ALLOW => "Write effects",
        OFF => "No effects",
        _ => "Ask me",
    }
}

/// Who orchestrates, as a choice says it: the connection and its model.
fn orchestrator(c: &AiConnection) -> String {
    let label = if kotlin::is_blank(&c.label) {
        providers::by_id(Some(&c.provider)).map_or(c.provider.as_str(), |p| p.label)
    } else {
        &c.label
    };
    format!("{label} \u{b7} {}", model_names::short_label(&c.model, &c.provider))
}

/// What the form comes to.
struct Read {
    routes: Vec<(&'static str, Resolved)>,
    profile: Result<RunProfile, String>,
    /// Why it cannot start.
    why: Option<String>,
    /// Whether that is Ai's answer under way.
    running: bool,
    fields: Fields,
}

impl Start {
    /// Each kind of agent's connection and model by the settings alone, where nobody runs crews: a family is known only where
    /// no provider's list is needed.
    fn by_settings(app: &App) -> Vec<(&'static str, Resolved)> {
        let ai = &app.settings().ai;
        let Some(panel) = ai.connection() else { return Vec::new() };
        let of = |role: &'static str| {
            let route = routes::on_device(&routes::route_for(&ai.routes, role), role, &ai.route_connections.0);
            (role, routes::resolve(&route, &ai.connections, Some(panel), &|_| None))
        };
        ROLES.iter().map(|role| of(role)).collect()
    }

    fn read(&self, app: &App) -> Read {
        let connection = app.settings().ai.connection();
        let (routes, priced, plan) = if crews::here(app) {
            self.routed.clone().map(|of| (of.roles, of.priced, of.plan)).unwrap_or_default()
        } else {
            let routes = Self::by_settings(app);
            let all: Vec<Resolved> = routes.iter().map(|(_, to)| to.clone()).collect();
            let (priced, plan) = connection.map_or((false, false), |panel| routes::budgetable(panel, &all));
            (routes, priced, plan)
        };
        let deck = app.builder.deck_id.clone();
        let web = app.held::<Webs>().and_then(|webs| webs.library().web_of(deck.as_deref())).map(|web| web.id.clone());
        let fields = Fields {
            brief: self.brief.clone(),
            preset: self.preset.to_string(),
            kind: self.kind.to_string(),
            minutes: self.minutes.clone(),
            dollars: self.dollars.clone(),
            deck_web: web.filter(|_| deck.is_some()),
            deck,
            write_effects: self.effects.to_string(),
            effects_cards: self.cards.clone(),
            inside_only: self.inside,
        };
        let profile = crew_form::read(&fields, priced, plan);
        let reads = crews::here(app) && self.routed.is_none();
        let unrouted = routes.iter().find_map(|(role, to)| match to {
            Resolved::Not(why) => Some(format!("The {role}s' model: {why}")),
            Resolved::To(_) => None,
        });
        // Said in words while Ai answers: a finger has no hover to read it by.
        let running = app.held::<AiState>().is_some_and(AiState::running);
        let why = if app.android {
            Some("Swarms run on the desktop app.".to_string())
        } else if connection.is_none() {
            Some("Set up a connection first.".to_string())
        } else if running {
            Some("Wait for the answer under way.".to_string())
        } else if self.starting.is_some() {
            Some("Starting\u{2026}".to_string())
        } else if reads {
            Some("Reading what each resolves to\u{2026}".to_string())
        } else {
            unrouted.or_else(|| profile.as_ref().err().cloned())
        };
        Read { routes, profile, why, running, fields }
    }

    /// Start, once: whoever runs the crews resolves the routes again and reads the form by them, away from the window.
    fn start(&mut self, app: &mut App, fields: Fields) {
        let Some(engine) = crews::engine(app) else {
            // On a desk they are here from the start: a window that keeps nothing has none to run.
            self.refused = Some("This window keeps nothing, so no swarm can run in it.".to_string());
            return;
        };
        self.refused = None;
        let awake = self.awake;
        let begins = move || {
            // First, so that a swarm never begins under a dialog that stays open.
            engine.keep_awake(awake).map_err(|why| format!("\u{201c}{KEEP_AWAKE}\u{201d} could not be kept: {why}"))?;
            engine.start(&fields)
        };
        match Work::begin("ai-crew-start", app.waker.clone(), move |_, tell| tell.say(begins())) {
            Ok(work) => self.starting = Some(work),
            Err(why) => self.refused = Some(why),
        }
    }

    /// What was read of the routes and what came of the start, taken in. Whether any was.
    fn hears(&mut self, app: &mut App) -> bool {
        let mut any = false;
        if let Some(came) = self.starting.as_ref().and_then(Work::next) {
            any = true;
            self.starting = None;
            match came {
                Came::Found(Ok(())) => {
                    hands::set_open(app, true);
                    app.finish_dialog();
                }
                Came::Found(Err(why)) | Came::Died(why) => self.refused = Some(why),
                Came::Over => {}
            }
        }
        if let Some(came) = self.reading.as_ref().and_then(Work::next) {
            any = true;
            self.reading = None;
            // One that broke down is said by the routes, which come to nothing: never by a wait without end.
            self.routed = Some(if let Came::Found(Some(routed)) = came { routed } else { Routed::default() });
        }
        let now = under(app);
        if self.read_for.as_ref() != Some(&now)
            && let Some(engine) = crews::engine(app)
        {
            self.read_for = Some(now);
            self.routed = None;
            any = true;
            let read = Work::begin("ai-crew-routes", app.waker.clone(), move |_, tell| tell.say(engine.routed()));
            self.reading = read.ok();
            if self.reading.is_none() {
                self.routed = Some(Routed::default());
            }
        }
        any
    }

    fn chosen(kit: &Kit, of: &str, words: &[&'static str], now: Option<usize>) -> Node {
        let words = words.iter().enumerate().map(|(i, words)| {
            let chosen = now == Some(i);
            kit.chosen_word(words, chosen, chosen).pressing(Press::new(format!("{of}{i}")))
        });
        kit.across(0, words.collect()).outside(vec![kit.flush_start()])
    }

    /// A short field: what is typed, or what it is for.
    fn short(&self, kit: &Kit, name: &str, placeholder: &str) -> Node {
        let kept = match name {
            MINUTES => &self.minutes,
            SPENDS => &self.dollars,
            _ => &self.cards,
        };
        let (said, caret) = parts::written(self.writing.as_ref(), name, kept);
        let field = kit.field_typed(said, None, placeholder, caret, None);
        field.outside(vec![Modifier::Width(kit.px(160.0)), Modifier::Press(Press::field(name))])
    }

    fn budget(&self, kit: &Kit, read: &Read) -> Node {
        let now = KINDS.iter().position(|kind| *kind == self.kind);
        let mut holds = vec![Self::chosen(kit, KIND, &KINDS.map(kind_name), now)];
        match self.kind {
            CLOCK => holds.push(self.short(kit, MINUTES, "Minutes")),
            DOLLARS => {
                holds.push(self.short(kit, SPENDS, "Dollars"));
                // What was understood of a sum typed, seen before Start is pressed (B1195).
                holds.extend(dollars::understood(&self.dollars).map(|sum| kit.words(&sum, false, false)));
            }
            _ => {}
        }
        // Why Start waits, under the budget it is about.
        let why = read.why.as_ref().filter(|_| read.running).or(self.refused.as_ref()).or(read.profile.as_ref().err());
        let why = why.filter(|_| !kotlin::is_blank(&self.brief));
        holds.extend(why.map(|why| kit.words(why, false, false)));
        let ends = if self.preset == OVERNIGHT {
            "It goes on to the end of its minutes without asking you; then every agent writes its report and stops."
        } else {
            "At four fifths of it you are asked once whether to go on; at the end every agent writes its report and stops."
        };
        let about =
            format!("{ends} What a run used is never refunded: Undo takes back what it wrote, not what it spent.");
        holds.push(kit.words(&about, false, true));
        labelled(kit, "Budget", holds)
    }

    fn orchestrates(&self, kit: &Kit, app: &App) -> Node {
        let connection = app.settings().ai.connection();
        let now = connection.map_or_else(|| "None set up".to_string(), orchestrator);
        let about = "It decides and gives the agents their work; it is the panel's connection, so this changes the panel's too.";
        let mut holds = vec![
            kit.choice_menu(&now).pressing(Press::labelled(quick::CONNECTION, "orchestrator")),
            kit.words(about, false, true),
        ];
        let provider = connection.and_then(|c| providers::by_id(Some(&c.provider)));
        if let Some((connection, provider)) = connection.zip(provider) {
            let (said, caret) = parts::written(self.writing.as_ref(), quick::TYPED, &self.typed);
            let field = quick::typed_id(kit, said, caret);
            let of = (connection, provider, &self.offered);
            let picker = quick::picker(kit, of, "Orchestrator's model", &self.typed, field);
            holds.push(picker.outside(vec![Modifier::Padding(0, kit.px(6.0), 0, 0)]));
        }
        labelled(kit, "Orchestrator", holds)
    }

    /// The models the agents run on, each said and priced before anything starts.
    fn agents(&self, kit: &Kit, app: &App, read: &Read) -> Node {
        let ai = &app.settings().ai;
        let preset = &ai.routes.preset;
        let place = crate::places::to(SettingsTopic::Runs, Some("Agents' models"), "Ai \u{203a} Agents' models");
        let all = format!("{} \u{b7} {place}", routes::words(preset));
        let mut holds = vec![
            kit.words(&all, false, true),
            kit.choice_menu(route::short(preset)).pressing(Press::labelled(AGENTS, "agents' models")),
        ];
        if preset == CUSTOM {
            let above = kit.px(6.0);
            let editors = ROLES.iter().map(|role| route::draw(kit, app, role, self.writing.as_ref()));
            holds.extend(editors.map(|editor| editor.outside(vec![Modifier::Padding(0, above, 0, 0)])));
        }
        if read.routes.is_empty() {
            holds.push(kit.words("Reading what each resolves to\u{2026}", false, true));
        }
        for (role, to) in &read.routes {
            let words = match to {
                Resolved::To(to) => to.words(),
                Resolved::Not(why) => why.clone(),
            };
            holds.push(kit.words(&format!("{}s: {words}", routes::capital(role)), false, false));
        }
        let named = read.profile.as_ref().map_or(self.preset, |profile| profile.name.as_str());
        let models: Vec<(String, String)> = read
            .routes
            .iter()
            .filter_map(|(role, to)| match to {
                Resolved::To(to) => Some(((*role).to_string(), to.model.clone())),
                Resolved::Not(_) => None,
            })
            .collect();
        for (role, was, now) in routes::changed(&self.seen, named, &models) {
            let said = format!("Changed since you last started this: {role}s now run on {now}, not {was}.");
            holds.push(kit.words(&said, true, false));
        }
        labelled(kit, "Agents' models", holds)
    }

    fn outside(&self, kit: &Kit) -> Node {
        let about = if self.inside {
            "No web, no rulings or community lists, no course pages, no provider's own search, for the swarm and every agent. \
             What it writes from your own words and the app's stays an inside write: kept by the review, never waiting on your \
             Keep for an outside source."
                .to_string()
        } else {
            let permissions = crate::places::to(SettingsTopic::Permissions, None, "Ai");
            format!(
                "Off: it may read outside as its preset and {permissions} allow, and a write made after that waits for your \
             Keep."
            )
        };
        let name = "Nothing from outside the app";
        let toggle = Self::chosen(kit, INSIDE, &["On", "Off"], Some(usize::from(!self.inside)));
        let toggle =
            toggle.with(Modifier::HeightIn(kit.line(), INFINITY)).outside(vec![Modifier::Describes(name.to_string())]);
        labelled(kit, name, vec![toggle, kit.words(&about, false, true)])
    }

    fn stays_awake(&self, kit: &Kit) -> Node {
        let name = KEEP_AWAKE;
        let about =
            "While a swarm works. The screen may still turn off. Kept for this computer, for the next swarm too.";
        let toggle = Self::chosen(kit, AWAKE, &["On", "Off"], Some(usize::from(!self.awake)));
        let toggle =
            toggle.with(Modifier::HeightIn(kit.line(), INFINITY)).outside(vec![Modifier::Describes(name.to_string())]);
        labelled(kit, name, vec![toggle, kit.words(about, false, true)])
    }

    fn effects(&self, kit: &Kit, app: &App) -> Node {
        let now = POLICIES.iter().position(|policy| *policy == self.effects);
        let mut holds = vec![Self::chosen(kit, EFFECTS, &POLICIES.map(effects_name), now)];
        let about = match self.effects {
            ALLOW => {
                holds.push(self.short(kit, CARDS, "Cards"));
                let cards =
                    kotlin::to_int_or_null(&self.cards).and_then(|n| usize::try_from(n).ok()).filter(|n| *n > 0);
                let cost = cards.map_or(String::new(), |n| format!(" \u{2014} {}", effects_cost(app, n)));
                format!(
                    "It may ask for up to that many cards' effects without asking you first{cost}. The swarm asks; the writing \
                     starts when you open Effects, and is spent there, not from the swarm's budget. What is written for its \
                     ask is Ai's script until you play it: a line checked through one says so, never \"checked\"."
                )
            }
            OFF => "It writes no card effects: it says in its report which would help.".to_string(),
            _ => "It asks in the Questions tray before any card's effects are written, with what it would cost."
                .to_string(),
        };
        holds.push(kit.words(&about, false, true));
        labelled(kit, "Card effects", holds)
    }

    fn takes(&mut self, app: &mut App, input: &Input<'_>) -> bool {
        if let Some(took) = route::takes(app, &mut self.writing, input) {
            return took;
        }
        let Some(writing) = &mut self.writing else { return false };
        match writing.takes(input) {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => {
                let name = self.writing.take().map(|writing| writing.name);
                if name.as_deref() == Some(quick::TYPED) {
                    self.use_typed(app);
                }
            }
            Wrote::Changed => {
                let text = writing.field.text();
                let kept: String = match writing.name.as_str() {
                    MINUTES => figures(text, 4),
                    CARDS => figures(text, 3),
                    SPENDS => dollars::kept(text).to_string(),
                    quick::TYPED => kotlin::trim(text).to_string(),
                    _ => text.to_string(),
                };
                let field = match writing.name.as_str() {
                    MINUTES => &mut self.minutes,
                    CARDS => &mut self.cards,
                    SPENDS => &mut self.dollars,
                    quick::TYPED => &mut self.typed,
                    _ => &mut self.brief,
                };
                field.clone_from(&kept);
                if writing.name != quick::TYPED {
                    writing.kept(kept);
                }
            }
        }
        true
    }

    fn use_typed(&self, app: &mut App) {
        let typed = self.typed.clone();
        quick::tweak(app, |c| c.model = typed);
    }
}

/// A preset of the agents' models, by the words before what it means.
/// What so many cards' effects would cost on the connection in use, as the Effects app says it.
fn effects_cost(app: &App, cards: usize) -> String {
    let asked = effects::asked(app).or_else(|| app.held::<AiState>().map(|ai| &ai.asked));
    let connection = app.settings().ai.connection();
    let model = connection.map(|c| c.model.as_str());
    let per = fx_asks::per_card(asked.unwrap_or(&fx_asks::FxAsked::default()), model);
    let price = connection.and_then(|c| prices::of_connection(&c.provider, c.base_url.as_deref(), &c.model));
    format!("up to {cards} cards, {}", fx_asks::cost_words(&fx_asks::estimate(cards, per, price)))
}

impl Dialog for Start {
    fn title(&self, app: &App) -> String {
        if self.proposed { format!("{} proposes a swarm", app.assistant()) } else { "Start a swarm".to_string() }
    }

    fn describes(&self, app: &App) -> Option<String> {
        Some(format!(
            "{} works on it with agents of its own, at once. What they may do and spend is yours, set here; they never go past \
             your settings in {}.",
            app.assistant(),
            crate::places::to(SettingsTopic::Permissions, None, "Ai")
        ))
    }

    fn width(&self) -> f32 {
        560.0
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let read = self.read(app);
        let (said, caret) = parts::written(self.writing.as_ref(), BRIEF, &self.brief);
        let example = "Find the three lists that beat Labrynth most at regionals this month";
        let brief = kit.field_typed(said, Some("What to do"), example, caret, None);
        let brief = brief.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(BRIEF))]);
        let names: Vec<&str> = OFFERED.iter().map(|id| preset_name(id)).collect();
        let now = OFFERED.iter().position(|id| *id == self.preset);
        let presets = vec![Self::chosen(kit, PRESET, &names, now), kit.words(&preset_words(self.preset), false, true)];
        let parts = vec![
            brief,
            labelled(kit, "Start from", presets),
            self.budget(kit, &read),
            self.orchestrates(kit, app),
            self.agents(kit, app, &read),
            self.outside(kit),
            self.effects(kit, app),
            self.stays_awake(kit),
        ];
        Some(form(kit, parts))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let why = self.read(app).why;
        let style = ActionStyle { primary: true, disabled: why.is_some(), ..ActionStyle::default() };
        vec![
            kit.action("Cancel", ActionStyle::default()).pressing(Press::new(CANCEL)),
            kit.action("Start the swarm", style).pressing(Press::new(START).unless(why.is_some(), why.as_deref())),
        ]
    }

    fn chose_at(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> After {
        match name {
            quick::CONNECTION => {
                self.writing = None;
                app.menu = Some(quick::connections(app, drawn.under_choice(name), orchestrator));
            }
            quick::MODEL => {
                self.writing = None;
                app.menu = quick::models(app, &self.offered, drawn.under_choice(name));
            }
            AGENTS => {
                self.writing = None;
                app.menu = Some(route::presets(app, drawn.under_choice(name)));
            }
            _ if route::chose(app, drawn, name, &mut self.writing) => {}
            _ => return self.chose(app, name),
        }
        After::Stays
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        let kept = match name {
            BRIEF => &self.brief,
            MINUTES => &self.minutes,
            SPENDS => &self.dollars,
            CARDS => &self.cards,
            quick::TYPED => &self.typed,
            CANCEL => return After::Closes,
            _ => {
                let at = |of: &str| name.strip_prefix(of).and_then(|at| at.parse::<usize>().ok());
                if let Some(preset) = at(PRESET).and_then(|at| OFFERED.get(at)) {
                    self.minutes = crew_form::chosen(&self.minutes, self.preset, preset, self.night);
                    self.preset = preset;
                } else if let Some(kind) = at(KIND).and_then(|at| KINDS.get(at)) {
                    self.kind = kind;
                } else if let Some(policy) = at(EFFECTS).and_then(|at| POLICIES.get(at)) {
                    self.effects = policy;
                } else if let Some(way) = at(INSIDE) {
                    self.inside = way == 0;
                } else if let Some(way) = at(AWAKE) {
                    self.awake = way == 0;
                } else if name == quick::USE {
                    self.use_typed(app);
                } else if name == START {
                    let read = self.read(app);
                    if read.why.is_none() {
                        self.start(app, read.fields);
                    }
                }
                return After::Stays;
            }
        };
        self.writing = Some(Writing::new(name, kept, false));
        After::Stays
    }

    fn out_of_sight(&mut self, app: &mut App) {
        // One on its way is asked for, and no draft any more.
        if self.starting.is_none() {
            drafts::put(app, &kept_by(&self.began), Draft::of("").with(BRIEF, &self.brief, &self.began));
        }
    }

    fn typed(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Typed(words))
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        self.takes(app, &Input::Key(key, false, false, false))
    }

    fn said(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }

    fn lives(&mut self, app: &mut App, _: bool, _: i64) -> bool {
        // A model or a connection chosen from a menu is what its field says next.
        let model = app.settings().ai.connection().map(|c| c.model.clone()).unwrap_or_default();
        let changed = std::mem::replace(&mut self.on, model.clone()) != model;
        if changed && self.writing.is_none() {
            self.typed = model;
        }
        let heard = self.hears(app);
        self.offered.lives(app) || changed || heard
    }
}
