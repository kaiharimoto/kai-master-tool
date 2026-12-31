//! Ai's own settings (`ConnectionsSettings`, `TeachingSettings`, `PermissionSettings`, `MemorySettings`): its connection, what
//! it may do, its name, and the brain's switches.
//!
//! Whether Ai is there at all, what it may do and the limit a connection carries are the person's alone. Nothing but a press
//! on these rows writes them: no action of the app's names one, and no tool of Ai's is handed one (`AiSettings.INTERNAL`).

use neue_core::ai::advisor;
use neue_core::ai::chessy::chessy::CHESSY_NAME;
use neue_core::ai::memory::persona;
use neue_core::ai::providers::prices;
use neue_core::ai::providers::providers::{self, Provider};
use neue_core::ai::tool_tiers::{self, ALLOW, ASK, OFF, ToolTier};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlin;
use neue_core::settings::settings_catalog::{self as catalog, SettingsTopic};
use neue_core::stored::generated::{AiConnection, AiPrefs, TierCeiling};
use neue_kit::kit::ActionStyle;
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};

use super::super::forms::{Forms, LINE, Line};
use super::super::seminar;
use super::{Sheet, Switch, at, set, shows};
use crate::ai::usage::Usage;
use crate::ai::{face, hands, hearing, voice};
use crate::chessy::stage;
use crate::menus::Ask;
use crate::shell::{App, Drawn, Menu, Row};
use crate::sound::Sound;

/// The connection: set up or changed, one of those kept chosen, and the one in use forgotten.
const SET_UP: &str = "settings:ai:set-up";
const CONNECTION: &str = "settings:ai:connection";
const FORGET: &str = "settings:ai:forget";
/// How hard it thinks, chosen in a row or from a menu; how its thinking shows; its quick settings; and the model it may ask.
const EFFORT: &str = "settings:ai:effort:";
const EFFORTS: &str = "settings:ai:efforts";
const REASONING: &str = "settings:ai:reasoning:";
const QUICK: &str = "settings:ai:quick";
const ADVISOR: &str = "settings:ai:advisor";
/// The limit of the connection's own, and what Ai may do by itself, a tier and its place among the policies.
const LIMIT: &str = "settings:ai:limit";
const TIER: &str = "settings:ai:tier:";
/// What it is called.
pub(in crate::pages::settings) static NAME: Line = Line {
    name: "settings:ai:name",
    // `AiPrefs.MAX_NAME`.
    most: 24,
    kept: |app| &app.settings().ai.name,
    done: |app, forms| rename(app, forms),
    ..LINE
};
const RENAME: &str = "settings:ai:rename";
const LANGUAGE: &str = "settings:seminars:language";
const FETCH: &str = "settings:seminars:fetch";
/// Who answers, Ai or Chessy; and how she broke in, played again.
const PERSONA: &str = "settings:ai:persona:";
const PLAY: &str = "settings:ai:takeover";

/// What it knows: its files read, its voice, their folder, and all of it forgotten.
const BRAIN: &str = "settings:ai:brain";
const VOICE: &str = "settings:ai:voice";
const FOLDER: &str = "settings:ai:folder";
const FORGET_ALL: &str = "settings:ai:forget-all";
/// Test scores.
const SCORES: &str = "settings:ai:scores";

/// The most rows of choices stand in; more are a menu.
const IN_A_ROW: usize = 5;
/// How wide the name's field is, in dp.
const NAME_WIDE: f32 = 220.0;
/// How wide its mark is at the top of its settings, in dp.
const NAMED: f32 = 28.0;

const REASONINGS: [(&str, &str); 3] = [("folded", "Folded"), ("open", "Open"), ("hidden", "Hidden")];
/// `TierPrefs.POLICIES`, and what each is called.
const POLICIES: [(&str, &str); 3] = [(ALLOW, "Allow"), (ASK, "Ask me first"), (OFF, "Off")];
/// `TierCeiling.PRESETS`: what a connection's limit is called, and what it holds changes, reaching outside and deleting to.
const LIMITS: [(&str, [&str; 3]); 4] = [
    ("No limit", [ALLOW, ALLOW, ALLOW]),
    ("Ask me first", [ASK, ASK, ASK]),
    ("No web", [ALLOW, OFF, ALLOW]),
    ("Read only", [OFF, OFF, OFF]),
];
/// The tiers a person chooses for, in the page's order.
const TIERS: [(ToolTier, &str, &str); 3] = [
    (ToolTier::Write, "Changes", "Edit decks, groups, notes and settings."),
    (ToolTier::Destructive, "Deleting", "Delete a deck, web or Ai World app. Deletion is permanent."),
    (ToolTier::Outward, "Outside the app", "Reach the web and external services, including Python in Ai World."),
];

pub(super) const ON: Switch =
    Switch { name: "settings:ai:on:", read: |app| app.settings().ai.enabled, write: hands::enable };
const CODE: Switch = Switch {
    name: "settings:ai:code:",
    read: |app| app.settings().ai.code_proofs,
    write: |app, on| app.update_settings(|s| s.ai.code_proofs = on),
};
const INSIGHTS: Switch = Switch {
    name: "settings:ai:insights:",
    read: |app| app.settings().ai.brain_insights,
    write: |app, on| app.update_settings(|s| s.ai.brain_insights = on),
};
const RETRIEVAL: Switch = Switch {
    name: "settings:ai:retrieval:",
    read: |app| app.settings().ai.brain_retrieval,
    write: |app, on| app.update_settings(|s| s.ai.brain_retrieval = on),
};
const COOLING: Switch = Switch {
    name: "settings:ai:cooling:",
    read: |app| app.settings().ai.sleep_cue_cooling,
    write: |app, on| app.update_settings(|s| s.ai.sleep_cue_cooling = on),
};
const CAT: Switch = Switch {
    name: "settings:ai:cat:",
    read: |app| app.settings().ai.cat_mode,
    write: |app, on| app.update_settings(|s| s.ai.cat_mode = on),
};
const HORN: Switch = Switch {
    name: "settings:ai:horn:",
    read: |app| app.settings().ai.takeover_sound,
    write: |app, on| app.update_settings(|s| s.ai.takeover_sound = on),
};
const PETS: Switch = Switch {
    name: "settings:ai:pets:",
    read: |app| app.settings().ai.pet_sound,
    write: |app, on| app.update_settings(|s| s.ai.pet_sound = on),
};
const STUDIES: Switch = Switch {
    name: "settings:ai:studies:",
    read: |app| app.settings().ai.study_as_crew,
    write: |app, on| app.update_settings(|s| s.ai.study_as_crew = on),
};
pub(super) const SWITCHES: [Switch; 9] = [ON, CODE, INSIGHTS, RETRIEVAL, COOLING, STUDIES, CAT, HORN, PETS];

/// The provider of the connection in use, where it is one this version knows.
fn provider(ai: &AiPrefs) -> Option<&'static Provider> {
    providers::by_id(Some(&ai.connection()?.provider))
}

/// What a connection is called: its own name, else its service's.
fn called(connection: &AiConnection) -> &str {
    if !kotlin::is_blank(&connection.label) {
        return &connection.label;
    }
    providers::by_id(Some(&connection.provider)).map_or(connection.provider.as_str(), |p| p.label)
}

/// A connection in the menu of them all: its name and its model.
fn whole(connection: &AiConnection) -> String {
    let label = if kotlin::is_blank(&connection.label) { &connection.provider } else { &connection.label };
    if kotlin::is_blank(&connection.model) { label.clone() } else { format!("{label} \u{b7} {}", connection.model) }
}

/// How hard it thinks, in words (`effortWords`).
fn effort_said(effort: &str) -> &str {
    match effort {
        "" => "Default",
        "none" => "None",
        "minimal" => "Minimal",
        "low" => "Low",
        "medium" => "Medium",
        "high" => "High",
        "xhigh" => "Extra high",
        "max" => "Max",
        other => other,
    }
}

/// Every effort there is to choose, the model's own first; none where the model cannot be told.
fn efforts(ai: &AiPrefs) -> Vec<&'static str> {
    let told = provider(ai).map_or(&[][..], |p| p.efforts);
    if told.is_empty() { Vec::new() } else { std::iter::once("").chain(told.iter().copied()).collect() }
}

/// The models the connection in use may ask, those whose price is known (`Advisor.choices`).
fn advisors(connection: &AiConnection) -> Vec<&'static str> {
    let priced =
        |model: &str| prices::of_connection(&connection.provider, connection.base_url.as_deref(), model).is_some();
    advisor::choices(&connection.provider, &connection.model, &priced)
}

/// The advisor the settings show: the one kept, while it is still one there is to choose.
fn advising(connection: &AiConnection) -> &str {
    advisors(connection).into_iter().find(|model| *model == connection.advisor).unwrap_or("None")
}

fn ceiling(of: [&str; 3]) -> TierCeiling {
    let [write, outward, destructive] = of.map(str::to_string);
    TierCeiling { write, outward, destructive }
}

/// Which limit a connection's ceiling is; none for one no preset names.
fn limit(connection: &AiConnection) -> Option<usize> {
    let now = connection.ceiling.fitted();
    LIMITS.iter().position(|(_, of)| ceiling(*of) == now)
}

fn policy_said(policy: &str) -> &'static str {
    POLICIES.iter().find(|(id, _)| *id == policy).map_or("Off", |(_, said)| said)
}

/// Whether the settings of `topic`'s row have what they need of the connection.
pub(super) fn thinks(app: &App) -> bool {
    let ai = &app.settings().ai;
    ai.enabled && !efforts(ai).is_empty()
}

/// Whether there is a model the connection in use may ask.
pub(super) fn advises(app: &App) -> bool {
    let ai = &app.settings().ai;
    ai.enabled && ai.connection().is_some_and(|c| !advisors(c).is_empty())
}

impl Sheet<'_> {
    pub(super) fn connections(&mut self) {
        let (app, goes) = (self.app, ActionStyle { goes: true, ..ActionStyle::default() });
        let ai = &app.settings().ai;
        let name = app.assistant();
        if ai.enabled {
            self.rows.push(crate::ai::marked(self.kit, app, NAMED, false));
        }
        let help = if ai.enabled {
            let key = super::chord(DeskAction::AiPanel);
            let key = if key.is_empty() { "its button" } else { &key };
            format!(
                "{name} is on: in the bar, on {key}, beside every page. Off stops it and hides every trace of it; what it \
                 remembers is kept."
            )
        } else {
            "Off: nothing of the assistant shows anywhere in the app. Turn it on to set it up.".to_string()
        };
        let on = self.toggle(&ON);
        self.row("Assistant", &help, Some(&ON), on);
        if !ai.enabled {
            return;
        }
        let of = provider(ai);
        let help = of.map_or_else(
            || {
                "Not connected yet. The wizard walks you through a Claude or ChatGPT plan, an API key, or a model on your \
                 own machine."
                    .to_string()
            },
            |p| {
                let model = ai.connection().map(|c| c.model.as_str()).filter(|model| !kotlin::is_blank(model));
                let model = model.map_or_else(String::new, |model| format!(" \u{b7} {model}"));
                format!("{}{model}. {}", p.label, p.blurb)
            },
        );
        let words = if of.is_none() { "Set up" } else { "Change" };
        let mut does = vec![self.action(SET_UP, words, ActionStyle { primary: of.is_none(), ..goes }, None)];
        if let Some(connection) = ai.connection() {
            if ai.connections.len() > 1 {
                does.push(self.menu(CONNECTION, &whole(connection), "connection"));
            }
            does.push(self.action(FORGET, "Forget", ActionStyle::default(), None));
        }
        let does = Node::flow(self.px(8.0), Along::Start, self.px(8.0), does);
        self.row("Connection", &help, None, does);
        self.thinking(ai);
        let now = REASONINGS.iter().position(|(id, _)| *id == ai.show_reasoning);
        let shows = self.choice(REASONING, &REASONINGS.map(|(_, said)| said), now);
        self.row(
            "Reasoning",
            "How its thinking shows above an answer, where the model shares it: its first lines, all of it, or none. \
             Reading it is a way to learn along.",
            None,
            shows,
        );
        let quick = self.action(QUICK, "Open", ActionStyle { opens: true, ..ActionStyle::default() }, None);
        self.row(
            "Chat settings",
            "Choose the model, context window, voice and fact-checking for the assistant.",
            None,
            quick,
        );
        if let Some(connection) = ai.connection().filter(|c| !advisors(c).is_empty()) {
            let help = format!(
                "A stronger model {name} may consult while it answers, at that model's price, counted in what runs use. A \
                 conversation keeps the advisor it started with. Off at the table and in matches."
            );
            let asks = self.menu(ADVISOR, advising(connection), "advisor");
            self.row(&format!("Advisor on {}", called(connection)), &help, None, asks);
        }
    }

    /// `Thinking`: five or fewer in a row; more, the one in force and the rest a press away.
    fn thinking(&mut self, ai: &AiPrefs) {
        let all = efforts(ai);
        if all.is_empty() {
            return;
        }
        let control = if all.len() <= IN_A_ROW {
            let words: Vec<&str> = all.iter().map(|effort| effort_said(effort)).collect();
            self.choice(EFFORT, &words, all.iter().position(|effort| *effort == ai.effort))
        } else {
            self.menu(EFFORTS, effort_said(&ai.effort), "thinking")
        };
        self.row(
            "Thinking",
            "How hard it thinks before answering, where the model can be told. Higher is slower and costs more.",
            None,
            control,
        );
    }

    pub(super) fn permissions(&mut self) {
        let (kit, ai) = (self.kit, &self.app.settings().ai);
        let connection = ai.connection();
        if let Some(connection) = connection {
            let now = limit(connection).map_or("Custom", |at| LIMITS[at].0);
            let limits = self.menu(LIMIT, now, "connection limit");
            let label = format!("Limit on {}", called(connection));
            self.row(&label, "This connection can apply a stricter permission.", None, limits);
        }
        let over = if self.app.builder.form.phone() { 24.0 } else { 40.0 };
        let heading = kit.label("Default permissions", false).is(Is::a(What::Heading)).with(Modifier::Padding(
            0,
            self.px(over),
            0,
            self.px(8.0),
        ));
        self.rows.push(heading);
        for (of, (tier, label, help)) in TIERS.iter().enumerate() {
            let chosen = tool_tiers::chosen(*tier, ai);
            let held = connection.filter(|_| tool_tiers::capped(*tier, ai, connection));
            let note = held.map(|connection| {
                let policy = tool_tiers::policy(*tier, ai, Some(connection));
                format!("With {} \u{b7} {}", called(connection), policy_said(&policy))
            });
            let name = format!("{TIER}{of}");
            let control = if self.app.builder.form.phone() || self.stacked() {
                self.menu(&name, policy_said(&chosen), label)
            } else {
                let now = POLICIES.iter().position(|(id, _)| *id == chosen);
                self.choice(&format!("{name}:"), &POLICIES.map(|(_, said)| said), now)
            };
            self.noted(label, (help, note.as_deref()), None, control);
        }
    }

    pub(super) fn teaching(&mut self) {
        let chessy = face::chessy(self.app);
        let who = self.choice(PERSONA, &[&self.app.settings().ai.name, CHESSY_NAME], Some(usize::from(chessy)));
        self.row(
            "Who answers",
            "Ai, or Chessy, the cat girl who broke in. The same tools and the same care; Chessy is cute evil about it.",
            None,
            who,
        );
        if chessy {
            let on = self.toggle(&CAT);
            self.row(
                "Cat mode",
                "Her full cat voice in every answer, nya and all (/catmode). Off, only her greetings and asides have it; \
                 card names, numbers and rulings never do.",
                Some(&CAT),
                on,
            );
        }
        let plays = vec![
            self.action(PLAY, "Play it", ActionStyle::default(), None),
            self.kit.label("Sound", false),
            self.toggle(&HORN),
        ];
        let plays = Node::row(self.px(12.0), Bias::CENTER, plays);
        self.row(
            "Takeover",
            "How Chessy broke in, played again (/takeover), and whether it plays its sound: the horn, her chime, the \
             glitches.",
            Some(&HORN),
            plays,
        );
        if chessy {
            let on = self.toggle(&PETS);
            self.row(
                "Petting sounds",
                "Her meows, purrs and giggles, the toys and the chimes, when you play with her (hold her face in the chat \
                 box).",
                Some(&PETS),
                on,
            );
        }
        self.name();
        if !self.app.android {
            self.seminars();
        }
    }

    /// The speech models, and the chosen one's download where it is not here: this is where a person is sent for it.
    fn speech_model(&self) -> Node {
        let choice = voice::choice(self.kit, self.app);
        let wanted = hearing::model(self.app);
        if !self.app.held::<Sound>().is_some_and(|sound| sound.needs_model(wanted)) {
            return choice;
        }
        let fetch = match hearing::fetched(self.app) {
            Some(here) => self.kit.words(&format!("Downloading the speech model \u{b7} {here}%"), false, true),
            None => self.kit.action(&voice::download(self.app), ActionStyle::default()).pressing(Press::new(FETCH)),
        };
        let fetch = if hearing::fetching(self.app) { fetch } else { fetch.outside(vec![self.kit.flush_start()]) };
        Node::column(self.px(8.0), Bias::START, vec![choice, fetch])
    }

    fn seminars(&mut self) {
        let name = self.app.assistant();
        let model = format!("What writes your seminars out, on this computer: the same model as {name}'s voice.");
        self.seminar("Seminars");
        let model_choice = self.speech_model();
        self.row("Seminar speech model", &model, None, model_choice);
        let any = self.app.settings().ai.voice_model == "base";
        let language = if any {
            "The language you speak in your seminars. Auto lets the model tell."
        } else {
            "The English models hear English; choose Any language above for another."
        };
        let menu = self.menu(LANGUAGE, seminar::language(self.app), "language");
        self.row("Seminar language", language, None, menu);
        self.seminar("Keep a seminar's sound");
    }

    pub(super) fn runs(&mut self) {
        let name = self.app.assistant().to_string();
        for label in catalog::rows(SettingsTopic::Runs) {
            if !shows(self.app, SettingsTopic::Runs, label)
                || self.lab(label)
                || self.weak(label)
                || (label == "Remote" && self.remote())
            {
                continue;
            }
            if label == "Usage" {
                let used = self.app.held::<Usage>().map(Usage::lines).unwrap_or_default();
                let used = used.iter().map(|line| self.kit.words(line, false, false)).collect();
                self.row(label, &about(label, &name), None, Node::column(0, Bias::START, used));
                continue;
            }
            if self.running(label, &about(label, &name)) {
                continue;
            }
            if label != "Test scores" {
                self.not_here(label, &about(label, &name));
                continue;
            }
            let help = format!(
                "How {name} scores on questions with known answers \u{2014} odds, rulings, decklists, card facts and duel \
                 puzzles \u{2014} and on planted mistakes for the fact-checker, all graded by the app, each with a verdict and \
                 what a run costs."
            );
            let open = self.action(SCORES, "Open", ActionStyle { goes: true, ..ActionStyle::default() }, None);
            self.row(label, &help, None, open);
        }
        self.trials();
    }

    fn name(&mut self) {
        let now = &self.app.settings().ai.name;
        let field = self.forms.draw(self.kit, self.app, &NAME, "Ai", false);
        let mut does = vec![field.outside(vec![Modifier::Width(self.px(NAME_WIDE))])];
        let said = self.forms.says(self.app, &NAME);
        let trimmed = kotlin::trim(said);
        if trimmed != now && !trimmed.is_empty() {
            does.push(self.action(RENAME, "Rename", ActionStyle::default(), None));
        }
        let does = Node::row(self.px(12.0), Bias::CENTER, does);
        self.row("Name", "What it is called. Ai by default, after the Ignis of VRAINS.", None, does);
    }

    pub(super) fn memory(&mut self) {
        let name = self.app.assistant().to_string();
        let plain = ActionStyle::default();
        let mut does = vec![self.action(BRAIN, "Open", plain, None), self.action(VOICE, "Voice", plain, None)];
        if !self.app.android {
            does.push(self.action(FOLDER, "Open folder", plain, None));
        }
        does.push(self.action(FORGET_ALL, "Forget everything", plain, None));
        let does = Node::flow(self.px(8.0), Along::Start, self.px(8.0), does);
        self.row(
            "What it knows",
            "Its voice, what it has learned about you, its own notes, and notes on your decks and webs: markdown files you \
             can read and edit.",
            None,
            does,
        );
        let brain = [
            (
                format!("Numbers from {name}'s code"),
                format!(
                    "Whether a number {name}'s own admitted code computed may stand behind a guide entry, always said as \
                     its code's, apart from the app's."
                ),
                &CODE,
            ),
            (
                "The brain's insights".to_string(),
                "Patterns the app finds in your games and hypotheses tested only on games played after them. Off until you \
                 turn it on."
                    .to_string(),
                &INSIGHTS,
            ),
            (
                "The brain at the table".to_string(),
                format!(
                    "At the duel table, {name} reads its playbook by card and by how well each entry was checked, and \
                     never reads one a check contradicted. Off, it reads as before."
                ),
                &RETRIEVAL,
            ),
            (
                "Cooled items at the table".to_string(),
                "With the brain at the table on, the items a sleep cooled come after every other one, shown only where room \
                 is left. Nothing is deleted. Off, the table reads no cooling."
                    .to_string(),
                &COOLING,
            ),
        ];
        for (label, help, switch) in brain {
            let ways = self.toggle(switch);
            self.row(&label, &help, None, ways);
        }
        if self.app.android {
            return;
        }
        let studies = self.toggle(&STUDIES);
        self.row(
            "Studies as swarms",
            "A course study or a self-study runs as a swarm of its own, held to its deck (and its course) and kept from \
             writing beside a sleep, an exam or another swarm on that deck. What it writes is the same. Off, studies run as \
             before.",
            None,
            studies,
        );
        self.swarm("Heavy Swarm");
        if self.app.settings().ai.heavy_swarm {
            for label in [
                "Study a line",
                "Campaigns",
                "Keep the computer awake",
                "Start when you log in",
                "The advisor's journal",
            ] {
                self.swarm(label);
            }
        }
    }
}

/// What a setting of the runs' is for.
fn about(label: &str, name: &str) -> String {
    match label {
        "Usage" => format!(
            "What {name}'s runs used on this device, by connection: an API's dollars at list prices, and a plan's use as the app \
             counted it \u{2014} an estimate, since the plan's own meter cannot be read yet."
        ),
        "Agents' models" => format!(
            "Which model {name}'s agents run on \u{2014} scouts, workers and advisors, each on any connection you have set up. \
             Same as the panel is the default; a preset names the newest of a family, read from your provider when a run starts, \
             so its price can change when a new model appears. Your own sets each kind of agent by hand. The start dialog shows \
             what each comes to."
        ),
        "Sleep" => format!(
            "How Sleep with {name} runs: the minutes it may take, a spending cap at list prices, its connection and thinking, and \
             whether it proposes merges and distils. Every change it proposes still waits for your Keep."
        ),
        "Schedules" => format!(
            "Swarms {name} runs on a rhythm, each one a yes of yours. They run on the computer that said yes, while the app is \
             open, each run a new conversation."
        ),
        _ => String::new(),
    }
}

/// The policy chosen for the tier `of`. Deleting is asked first unless it is always allowed, and off is off.
fn allow(app: &mut App, of: usize, to: usize) {
    let (Some((tier, ..)), Some((policy, _))) = (TIERS.get(of), POLICIES.get(to)) else { return };
    set(app, |s| match tier {
        ToolTier::Read => {}
        ToolTier::Write => s.ai.tiers.write = (*policy).to_string(),
        ToolTier::Outward => s.ai.tiers.outward = (*policy).to_string(),
        ToolTier::Destructive => {
            s.ai.always_allow = *policy == ALLOW;
            s.ai.tiers.destructive = if *policy == OFF { OFF } else { ASK }.to_string();
        }
    });
}

/// The connection in use changed in place.
fn tweak(app: &mut App, change: impl FnOnce(&mut AiConnection)) {
    let Some(id) = app.settings().ai.connection().map(|c| c.id.clone()) else { return };
    set(app, |s| {
        if let Some(connection) = s.ai.connections.iter_mut().find(|c| c.id == id) {
            change(connection);
        }
    });
}

fn connections_menu(app: &App, at: (f32, f32)) -> Menu {
    let now = app.settings().ai.connection().map(|c| c.id.clone());
    let row = |connection: &AiConnection| {
        let id = connection.id.clone();
        let chosen = now.as_ref() == Some(&id);
        Row::new(id.clone(), whole(connection), move |app: &mut App| hands::use_connection(app, &id)).chosen(chosen)
    };
    Menu::new("settings-connection", at, app.settings().ai.connections.iter().map(row).collect())
}

fn efforts_menu(app: &App, at: (f32, f32)) -> Menu {
    let ai = &app.settings().ai;
    let row = |effort: &'static str| {
        Row::new(format!("effort-{effort}"), effort_said(effort), move |app: &mut App| {
            set(app, |s| s.ai.effort = effort.to_string());
        })
        .chosen(effort == ai.effort)
    };
    Menu::new("settings-thinking", at, efforts(ai).into_iter().map(row).collect())
}

fn advisors_menu(app: &App, at: (f32, f32)) -> Option<Menu> {
    let connection = app.settings().ai.connection()?;
    let now = advising(connection);
    let row = |model: &'static str| {
        let words = if model.is_empty() { "None" } else { model };
        Row::new(format!("advisor-{model}"), words, move |app: &mut App| {
            tweak(app, |c| c.advisor = model.to_string());
        })
        .chosen(words == now)
    };
    let all = std::iter::once("").chain(advisors(connection));
    Some(Menu::new("settings-advisor", at, all.map(row).collect()))
}

fn limits_menu(app: &App, at: (f32, f32)) -> Option<Menu> {
    let now = limit(app.settings().ai.connection()?);
    let row = |(i, (words, of)): (usize, &(&'static str, [&'static str; 3]))| {
        let of = *of;
        Row::new(format!("limit-{i}"), *words, move |app: &mut App| tweak(app, |c| c.ceiling = ceiling(of)))
            .chosen(now == Some(i))
    };
    Some(Menu::new("settings-limit", at, LIMITS.iter().enumerate().map(row).collect()))
}

fn policies_menu(app: &App, of: usize, at: (f32, f32)) -> Option<Menu> {
    let now = tool_tiers::chosen(TIERS.get(of)?.0, &app.settings().ai);
    let row = |(to, (id, words)): (usize, &(&'static str, &'static str))| {
        Row::new(format!("policy-{id}"), *words, move |app: &mut App| allow(app, of, to)).chosen(*id == now)
    };
    Some(Menu::new("settings-policy", at, POLICIES.iter().enumerate().map(row).collect()))
}

/// Ai called what was typed, unless that is nothing.
fn rename(app: &mut App, forms: &mut Forms) {
    let name = forms.says(app, &NAME).to_string();
    if !kotlin::is_blank(&name) {
        hands::rename(app, &name);
        forms.forget(app, &NAME);
    }
}

/// What pressing `name` does, where it is one of Ai's; whether it was.
pub(super) fn chose(app: &mut App, forms: &mut Forms, drawn: &Drawn<'_>, name: &str) -> bool {
    if name == RENAME {
        rename(app, forms);
        return true;
    }
    if let Some(rest) = name.strip_prefix(TIER) {
        if let Some((of, to)) = rest.split_once(':') {
            if let (Ok(of), Ok(to)) = (of.parse(), to.parse()) {
                allow(app, of, to);
            }
        } else if let Ok(of) = rest.parse() {
            app.menu = policies_menu(app, of, drawn.under_choice(name));
        }
        return true;
    }
    if let Some(i) = at(name, EFFORT) {
        if let Some(effort) = efforts(&app.settings().ai).get(i).copied() {
            set(app, |s| s.ai.effort = effort.to_string());
        }
        return true;
    }
    if let Some((id, _)) = at(name, REASONING).and_then(|at| REASONINGS.get(at)) {
        set(app, |s| s.ai.show_reasoning = (*id).to_string());
        return true;
    }
    if name == FETCH {
        // As the setup fetches it: nothing listens once it is here.
        hearing::fetch(app, true);
        return true;
    }
    if voice::chose(app, name) {
        return true;
    }
    if let Some(who) = at(name, PERSONA) {
        set(app, |s| s.ai.persona = if who == 1 { "chessy" } else { "ai" }.to_string());
        return true;
    }
    match name {
        PLAY => {
            let time = app.time;
            stage::take_over(app, time);
        }
        SET_UP => hands::set_up(app, false),
        LANGUAGE => app.menu = Some(seminar::languages(app, drawn.under_choice(name))),
        CONNECTION => app.menu = Some(connections_menu(app, drawn.under_choice(name))),
        FORGET => {
            if let Some(id) = app.settings().ai.connection().map(|c| c.id.clone()) {
                hands::forget(app, &id);
            }
        }
        EFFORTS => app.menu = Some(efforts_menu(app, drawn.under_choice(name))),
        QUICK => hands::open_settings(app),
        BRAIN => hands::look_into(app),
        SCORES => hands::open_scores(app),
        VOICE => hands::open_brain(app, persona::FILE),
        // Its files are a folder of the app's own.
        FOLDER => app.asked.push(Ask::DataFolder),
        FORGET_ALL => hands::ask_to_forget(app),
        ADVISOR => app.menu = advisors_menu(app, drawn.under_choice(name)),
        LIMIT => app.menu = limits_menu(app, drawn.under_choice(name)),
        _ => return false,
    }
    true
}
