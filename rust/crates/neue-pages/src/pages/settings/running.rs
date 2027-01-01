//! What Ai runs by itself, in Settings (`SettingsPage.kt`'s `RunSettings`): what each kind of agent runs on, how a sleep with Ai
//! runs, and the schedules, which run on the desk that said yes to them and nowhere else. All of it the person's alone.

use neue_core::ai::brain::sleep::sleep_profile::{self, EFFORTS};
use neue_core::ai::crew::routes::{self, CUSTOM, ROLES};
use neue_core::ai::crew::schedules as core;
use neue_core::kotlin;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_core::stored::generated::{AiConnection, SleepProfile};
use neue_kit::kit::{ActionStyle, Role};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use super::forms::first;
use super::rows::{Sheet, at, set};
use crate::ai::crew::route;
use crate::ai::crew::schedules::{self, Schedules};
use crate::ai::crews::{self, Engine, Standing};
use crate::desk::{Input, Outcome};
use crate::parts::{self, Writing};
use crate::shell::{App, Drawn, Field, Held, Menu, Row};
use crate::sync::device_name;

const AGENTS: &str = "settings:ai:agents";
const MINUTES: &str = "settings:sleep:minutes";
const DOLLARS: &str = "settings:sleep:dollars";
const CONNECTION: &str = "settings:sleep:connection";
const THINKS: &str = "settings:sleep:thinks";
const DOES: &str = "settings:sleep:does:";
/// What each action of a schedule begins with, then its id.
const CONFIRM: &str = "settings:schedule:confirm:";
const PAUSE: &str = "settings:schedule:pause:";
const RESUME: &str = "settings:schedule:resume:";
const DELETE: &str = "settings:schedule:delete:";
const HERE: &str = "settings:schedule:here:";

const MINUTES_OFFERED: [i32; 7] = [5, 10, 20, 30, 60, 120, 240];
const DOLLARS_OFFERED: [f64; 6] = [0.0, 0.25, 0.5, 1.0, 2.0, 5.0];
/// What a sleep may propose: what it is called, whether it merges and whether it distils.
const WAYS: [(&str, bool, bool); 3] = [
    ("Joins and shortens", true, true),
    ("Joins notes that say the same", true, false),
    ("Shortens long notes", false, true),
];

/// What an action of a schedule asks of the engine, given its id.
type Does = fn(&dyn Engine, &str) -> Result<(), String>;

/// The model of a route being typed.
#[derive(Default)]
struct Typed(Option<Writing>);

impl Held for Typed {
    fn make(_: &App) -> Self {
        Typed::default()
    }
}

fn called(connection: &AiConnection) -> &str {
    if kotlin::is_blank(&connection.label) { &connection.provider } else { &connection.label }
}

/// What the connection of a sleep is called: this device's own (`sleepConnection`), never another's.
fn on(app: &App, id: &str) -> String {
    if kotlin::is_blank(id) {
        return "The panel's".to_string();
    }
    let kept = app.settings().ai.connections.iter().find(|c| c.id == id);
    kept.map_or(id, called).to_string()
}

/// A cap in words: "At most $0.50".
fn cap(dollars: f64) -> String {
    if dollars == 0.0 {
        return "No cap".to_string();
    }
    let said = kotlin::double_to_string(dollars);
    let one = said.split_once('.').is_some_and(|(_, cents)| cents.len() == 1);
    format!("At most ${said}{}", if one { "0" } else { "" })
}

/// What a schedule is, and why it waits (`waits`), in words.
fn line(standing: &Standing) -> String {
    let (s, waits) = (&standing.schedule, standing.here && !standing.runs);
    let desk = if kotlin::is_blank(&s.desk_name) { "another computer" } else { &s.desk_name };
    let mut said = format!(
        "{} \u{b7} {} \u{b7} '{}', {}",
        first(&s.brief, 80),
        core::rhythm_words(s.every_minutes),
        s.profile.name,
        s.profile.budget.words()
    );
    if !standing.here {
        said.push_str(&format!(" \u{b7} made on {desk}, runs there"));
    }
    if waits {
        said.push_str(" \u{b7} changed on another device: confirm again to run it");
    }
    if s.paused {
        said.push_str(" \u{b7} paused");
    }
    said
}

impl Sheet<'_> {
    /// The setting the index calls `label`, if it is one of these and stands here. Whether it does.
    pub(super) fn running(&mut self, label: &str, help: &str) -> bool {
        let control = match label {
            "Agents' models" if crews::here(self.app) => self.agents(),
            "Sleep" => self.asleep(),
            "Schedules" if crews::here(self.app) => self.schedules(),
            _ => return false,
        };
        self.row(label, help, None, control);
        true
    }

    fn agents(&self) -> Node {
        let (kit, app) = (self.kit, self.app);
        let preset = &app.settings().ai.routes.preset;
        let mut parts = vec![
            self.menu(AGENTS, route::short(preset), "agents' models"),
            kit.words(routes::words(preset), false, false),
        ];
        if preset == CUSTOM {
            let writing = app.held::<Typed>().and_then(|typed| typed.0.as_ref());
            parts.extend(ROLES.iter().map(|role| route::draw(kit, app, role, writing)));
        }
        Node::column(self.px(4.0), Bias::START, parts)
    }

    fn asleep(&self) -> Node {
        let ai = &self.app.settings().ai;
        let (sleep, own) = (&ai.sleep, &ai.sleep_connection);
        let minutes = format!("{} min", sleep.minutes);
        let thinks = format!("Thinking {}", sleep.effort);
        let menus = vec![
            self.menu(MINUTES, &minutes, "minutes"),
            self.menu(DOLLARS, &cap(sleep.dollars), "spending cap"),
            self.menu(CONNECTION, &on(self.app, own), "connection"),
            self.menu(THINKS, &thinks, "thinking"),
        ];
        let way = match (sleep.merges, sleep.distils) {
            (true, true) => 0,
            (true, false) => 1,
            (false, _) => 2,
        };
        let shown = SleepProfile { connection: own.clone(), ..sleep.clone() };
        let name = ai.connections.iter().find(|c| c.id == *own).map(called).unwrap_or_default();
        let gap = self.px(6.0);
        let parts = vec![
            Node::flow(gap, Along::Start, 0, menus),
            self.choice(DOES, &WAYS.map(|(said, ..)| said), Some(way)),
            self.kit.words(&sleep_profile::words(&shown, name), false, false),
        ];
        Node::column(gap, Bias::START, parts)
    }

    fn schedules(&self) -> Node {
        let kit = self.kit;
        let Some(all) = self.app.held::<Schedules>().and_then(|kept| kept.all.as_ref()) else {
            return kit.words("Reading them\u{2026}", false, true);
        };
        if all.is_empty() {
            return kit.words("None yet.", false, false);
        }
        let mut parts = Vec::new();
        for standing in all {
            let id = &standing.schedule.id;
            let waits = standing.here && !standing.runs;
            let said = line(standing);
            // One that waits for a yes is what needs attention: Medium.
            let role = if waits { Role::TextMedium } else { Role::Text };
            parts.push(kit.nu_text(&said, role, kit.colors.ink, None, TextAlign::Left));
            let act = |says: &str, of: &str| {
                kit.action(says, ActionStyle::default()).pressing(Press::new(format!("{of}{id}")))
            };
            let mut ways = Vec::new();
            if waits {
                ways.push(act("Confirm", CONFIRM));
            }
            // The app cannot tell a computer that is gone from one that is asleep: it offers, and never asks by itself.
            if !standing.here {
                ways.push(act("Run it here instead", HERE));
            }
            ways.push(if standing.schedule.paused { act("Resume", RESUME) } else { act("Pause", PAUSE) });
            ways.push(act("Delete", DELETE));
            let ways = Node::flow(self.px(8.0), Along::Start, 0, ways);
            parts.push(ways.outside(vec![kit.flush_start()]));
        }
        Node::column(self.px(6.0), Bias::START, parts).with(Modifier::FillMaxWidth)
    }
}

/// How a sleep runs, changed.
fn sleeps(app: &mut App, change: impl FnOnce(&mut SleepProfile)) {
    set(app, |s| {
        let mut next = s.ai.sleep.clone();
        change(&mut next);
        s.ai.sleep = next.sanitised();
    });
}

fn minutes_menu(app: &App, under: (f32, f32)) -> Menu {
    let now = app.settings().ai.sleep.minutes;
    let mut all = MINUTES_OFFERED.to_vec();
    if !all.contains(&now) {
        all.push(now);
        all.sort_unstable();
    }
    let row = |m: i32| {
        Row::new(m.to_string(), format!("{m} min"), move |app: &mut App| sleeps(app, |s| s.minutes = m))
            .chosen(m == now)
    };
    Menu::new("settings-sleep-minutes", under, all.into_iter().map(row).collect())
}

fn dollars_menu(app: &App, under: (f32, f32)) -> Menu {
    let now = app.settings().ai.sleep.dollars;
    let same = |d: f64| d.total_cmp(&now).is_eq();
    let mut all = DOLLARS_OFFERED.to_vec();
    if !all.iter().any(|d| same(*d)) {
        all.push(now);
        all.sort_by(f64::total_cmp);
    }
    let row = |d: f64| {
        Row::new(kotlin::double_to_string(d), cap(d), move |app: &mut App| sleeps(app, |s| s.dollars = d))
            .chosen(same(d))
    };
    Menu::new("settings-sleep-dollars", under, all.into_iter().map(row).collect())
}

fn connections_menu(app: &App, under: (f32, f32)) -> Menu {
    let ai = &app.settings().ai;
    let ids = std::iter::once(String::new()).chain(ai.connections.iter().map(|c| c.id.clone()));
    let rows = ids.map(|id| {
        let (chosen, words) = (id == ai.sleep_connection, on(app, &id));
        Row::new(id.clone(), words, move |app: &mut App| {
            set(app, |s| {
                s.ai.sleep_connection.clone_from(&id);
                s.ai.sleep.connection = String::new();
            });
        })
        .chosen(chosen)
    });
    Menu::new("settings-sleep-connection", under, rows.collect())
}

fn thinks_menu(app: &App, under: (f32, f32)) -> Menu {
    let now = &app.settings().ai.sleep.effort;
    let row = |effort: &&'static str| {
        let to = *effort;
        Row::new(to, format!("Thinking {to}"), move |app: &mut App| sleeps(app, |s| s.effort = to.to_string()))
            .chosen(to == now)
    };
    Menu::new("settings-sleep-thinks", under, EFFORTS.iter().map(row).collect())
}

/// What pressing `name` does, where it is one of these; whether it was.
pub(super) fn chose(app: &mut App, drawn: &Drawn<'_>, name: &str) -> bool {
    let under = drawn.under_choice(name);
    let menu = match name {
        AGENTS => route::presets(app, under),
        MINUTES => minutes_menu(app, under),
        DOLLARS => dollars_menu(app, under),
        CONNECTION => connections_menu(app, under),
        THINKS => thinks_menu(app, under),
        _ => {
            if let Some((_, merges, distils)) = at(name, DOES).and_then(|at| WAYS.get(at)) {
                sleeps(app, |s| (s.merges, s.distils) = (*merges, *distils));
                return true;
            }
            if let Some(id) = name.strip_prefix(HERE).map(str::to_string) {
                let device = device_name(app);
                crews::does(app, "ai-schedule-yes", move |engine| engine.take_over(&id, &device).err());
                return true;
            }
            let ways: [(&str, Does); 4] = [
                (CONFIRM, |engine, id| engine.confirm(id).map(|_| ())),
                (PAUSE, |engine, id| engine.pause(id, true)),
                (RESUME, |engine, id| engine.pause(id, false)),
                (DELETE, |engine, id| engine.delete(id)),
            ];
            let found = ways.into_iter().find_map(|(of, does)| Some((name.strip_prefix(of)?.to_string(), does)));
            if let Some((id, does)) = found {
                // A yes waits for the person, and holds up nothing else.
                let lane = if name.starts_with(CONFIRM) { "ai-schedule-yes" } else { "ai-schedule" };
                crews::does(app, lane, move |engine| does(engine, &id).err());
                return true;
            }
            let mut writing = app.with(|typed: &mut Typed, _| typed.0.take());
            let took = route::chose(app, drawn, name, &mut writing);
            app.with(|typed: &mut Typed, _| typed.0 = writing);
            return took;
        }
    };
    app.menu = Some(menu);
    true
}

/// The topic turned to: nothing is being typed or pinned, and what the connections offer is asked for.
pub(super) fn opened(app: &mut App) {
    app.with(|typed: &mut Typed, _| typed.0 = None);
    if crews::here(app) {
        route::afresh(app);
    }
}

/// While `topic` is on show: what is drawn of it is read as it changes. Whether any was.
pub(super) fn settle(app: &mut App, topic: SettingsTopic) -> bool {
    match topic {
        SettingsTopic::Runs => schedules::settle(app),
        SettingsTopic::Memory => {
            crate::ai::swarm::campaigns::settle(app);
            false
        }
        _ => false,
    }
}

/// Whether a route's model has the keys.
pub(super) fn typing(app: &App) -> bool {
    app.held::<Typed>().is_some_and(|typed| typed.0.is_some())
}

/// What it says.
pub(super) fn field(app: &App) -> Option<&str> {
    app.held::<Typed>()?.0.as_ref().map(|writing| writing.field.text())
}

/// What the field that has the keys is pressed by.
pub(super) fn written_in(app: &App) -> Option<&str> {
    app.held::<Typed>()?.0.as_ref().map(|writing| writing.name.as_str())
}

/// What the window does to it, a choice or the caret moved, where it has the keys.
pub(super) fn edits(app: &mut App, change: &mut dyn FnMut(&mut Field)) -> bool {
    typing(app) && app.with(|typed: &mut Typed, _| parts::edits(&mut typed.0, change))
}

/// The keys let go of it. Whether it had them.
pub(super) fn lets_go(app: &mut App) -> bool {
    typing(app) && app.with(|typed: &mut Typed, _| typed.0.take()).is_some()
}

/// What is typed, while it has the keys.
pub(super) fn takes(app: &mut App, input: &Input<'_>) -> Outcome {
    let mut writing = app.with(|typed: &mut Typed, _| typed.0.take());
    let took = route::takes(app, &mut writing, input);
    app.with(|typed: &mut Typed, _| typed.0 = writing);
    if took.unwrap_or_default() { Outcome::done() } else { Outcome::default() }
}
