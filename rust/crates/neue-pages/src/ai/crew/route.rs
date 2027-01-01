//! What one kind of agent runs on (`RouteEditor.kt`), in the crew's start and in Settings: a connection, its model — a family of
//! Claude's where the connection offers them, else one by its id — and its thinking. Only the person's hand changes it.

use std::collections::HashSet;

use neue_core::ai::crew::routes::{self, CUSTOM, EFFORTS, FAMILIES, FAMILY_PROVIDERS, PRESETS, ROLES};
use neue_core::kotlin;
use neue_core::stored::generated::{AiConnection, Route};
use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;

use super::listed;
use crate::desk::Input;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{App, Drawn, Held, Menu, Row};

/// What each of a route's menus and its field begin with, then the role. Not the panel's `ai:`, whose presses are the
/// panel's wherever they are: these stand in Settings too.
const ON: &str = "agents:route:on:";
const KIND: &str = "agents:route:kind:";
const THINKS: &str = "agents:route:thinks:";
const ID: &str = "agents:route:id:";
const OF: &str = "agents:route:model:";
/// The choice of a model by its id.
const PINNED: &str = "pinned";

/// The roles whose model is being chosen by its id and has not been yet.
#[derive(Default)]
struct Pinning(HashSet<String>);

impl Held for Pinning {
    fn make(_: &App) -> Self {
        Pinning::default()
    }
}

/// None of the roles is being pinned, as an editor opens, and what their connections offer is asked for.
pub fn afresh(app: &mut App) {
    app.with(|pinning: &mut Pinning, _| *pinning = Pinning::default());
    lists(app);
}

/// The models of each role's connection asked for, where the person sets each by hand.
fn lists(app: &mut App) {
    if app.settings().ai.routes.preset != CUSTOM {
        return;
    }
    let all: Vec<AiConnection> = ROLES.iter().filter_map(|role| on(app, &of(app, role)).cloned()).collect();
    for connection in &all {
        listed::ask(app, connection);
    }
}

/// The preset's name alone.
pub fn short(preset: &str) -> &str {
    let words = routes::words(preset);
    words.split_once(':').map_or(words, |(name, _)| name)
}

/// The presets to choose from.
pub fn presets(app: &App, under: (f32, f32)) -> Menu {
    let now = &app.settings().ai.routes.preset;
    let rows = PRESETS.iter().map(|preset| {
        let to = (*preset).to_string();
        Row::new(*preset, short(preset), move |app: &mut App| {
            app.update_settings(|s| {
                // One's own start from what was chosen before.
                if to == CUSTOM {
                    s.ai.routes = s.ai.routes.custom();
                } else {
                    s.ai.routes.preset.clone_from(&to);
                }
            });
            lists(app);
        })
        .chosen(preset == now)
    });
    Menu::new("ai-agents", under, rows.collect())
}

/// `role`'s route as this device has it.
pub fn of(app: &App, role: &str) -> Route {
    let ai = &app.settings().ai;
    let kept = ai.routes.roles.0.iter().find(|(of, _)| of == role).map_or_else(routes::panels, |(_, r)| r.clone());
    routes::on_device(&kept, role, &ai.route_connections.0)
}

/// `role`'s route made `route`: its connection is this device's own, and the rest is every device's.
fn set(app: &mut App, role: &str, route: &Route) {
    app.update_settings(|s| {
        let kept = Route { connection: String::new(), ..route.clone() };
        s.ai.routes = s.ai.routes.with_role(role, kept);
        let own = &mut s.ai.route_connections.0;
        match own.iter_mut().find(|(of, _)| of == role) {
            Some((_, on)) => on.clone_from(&route.connection),
            None => own.push((role.to_string(), route.connection.clone())),
        }
    });
}

/// The connection a route runs on: its own, else the panel's.
fn on<'a>(app: &'a App, route: &Route) -> Option<&'a AiConnection> {
    let ai = &app.settings().ai;
    ai.connections.iter().find(|c| c.id == route.connection).or_else(|| ai.connection())
}

fn families(app: &App, route: &Route) -> bool {
    on(app, route).is_some_and(|on| FAMILY_PROVIDERS.contains(&on.provider.as_str()))
}

/// Which of the kinds of model it is on: its connection's own, a family, or one by its id.
fn kind(app: &App, role: &str, route: &Route) -> String {
    let pinning = app.held::<Pinning>().is_some_and(|pinning| pinning.0.contains(role));
    let named = !kotlin::is_blank(&route.model);
    if pinning || named || (!families(app, route) && !kotlin::is_blank(&route.family)) {
        PINNED.to_string()
    } else {
        route.family.clone()
    }
}

fn kind_words(kind: &str) -> String {
    match kind {
        "" => "Its own model".to_string(),
        PINNED => "A model of its list".to_string(),
        family => format!("Newest {}", routes::capital(family)),
    }
}

fn effort_words(effort: &str) -> String {
    if kotlin::is_blank(effort) { "Its thinking".to_string() } else { format!("Thinking {effort}") }
}

fn connection_words(app: &App, id: &str) -> String {
    if kotlin::is_blank(id) {
        return "The panel's".to_string();
    }
    let on = app.settings().ai.connections.iter().find(|c| c.id == id);
    let called = |c: &AiConnection| if kotlin::is_blank(&c.label) { c.provider.clone() } else { c.label.clone() };
    on.map_or_else(|| id.to_string(), called)
}

/// The models `route`'s connection offers; none until it has said, and where it cannot: one is then typed.
fn listing<'a>(app: &'a App, route: &Route) -> Option<&'a [String]> {
    listed::of(app, &on(app, route)?.id)
}

/// The editor of what `role` runs on.
pub fn draw(kit: &Kit, app: &App, role: &str, writing: Option<&Writing>) -> Node {
    let route = of(app, role);
    let press = |of: &str, says: &str| Press::labelled(format!("{of}{role}"), says);
    let menu = |words: &str, of: &str, says: &str| kit.choice_menu(words).pressing(press(of, says));
    let kind = kind(app, role, &route);
    // Beside the model's own, once one is pinned, it is which of them is asked for.
    let which = press(KIND, "model");
    let which = if kind == PINNED { which.told("which model") } else { which };
    let row = vec![
        menu(&connection_words(app, &route.connection), ON, "connection"),
        kit.choice_menu(&kind_words(&kind)).pressing(which),
        menu(&effort_words(&route.effort), THINKS, "thinking"),
    ];
    let mut parts = vec![kit.label(routes::role_words(role), false), Node::row(kit.px(6.0), Bias::CENTER, row)];
    if kind == PINNED && listing(app, &route).is_some() {
        let model = if kotlin::is_blank(&route.model) { "Choose a model" } else { &route.model };
        parts.push(menu(model, OF, "model"));
    } else if kind == PINNED {
        let name = format!("{ID}{role}");
        let (said, caret) = parts::written(writing, &name, &route.model);
        let own = on(app, &route).map(|on| on.model.as_str()).filter(|model| !kotlin::is_blank(model));
        let field = kit.dense_typed(said, own.unwrap_or("model id"), caret);
        parts.push(field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(name))]));
    }
    parts.push(kit.words(&routes::route_words(&route), false, true));
    Node::column(kit.px(4.0), Bias::START, parts).with(Modifier::FillMaxWidth)
}

/// A press on something of an editor's: a menu opened, or its field given the keys. Whether it was.
pub fn chose(app: &mut App, drawn: &Drawn<'_>, name: &str, writing: &mut Option<Writing>) -> bool {
    let role = |of: &str| name.strip_prefix(of).map(str::to_string);
    let under = drawn.under_choice(name);
    if let Some(role) = role(ID) {
        *writing = Some(Writing::new(name, &of(app, &role).model, false));
        return true;
    }
    let menu = if let Some(role) = role(ON) {
        let now = of(app, &role).connection;
        let ids = std::iter::once(String::new()).chain(app.settings().ai.connections.iter().map(|c| c.id.clone()));
        let rows = ids.map(|id| {
            let (chosen, words, role) = (id == now, connection_words(app, &id), role.clone());
            Row::new(id.clone(), words, move |app: &mut App| {
                app.with(|pinning: &mut Pinning, _| pinning.0.remove(&role));
                let route = of(app, &role);
                if route.connection != id {
                    // Another connection's models are not the last one's, so it starts from its own.
                    let route = Route { connection: id.clone(), model: String::new(), family: String::new(), ..route };
                    set(app, &role, &route);
                    lists(app);
                }
            })
            .chosen(chosen)
        });
        Menu::new("ai-route-on", under, rows.collect())
    } else if let Some(role) = role(KIND) {
        let route = of(app, &role);
        let now = kind(app, &role, &route);
        let offered = if families(app, &route) { FAMILIES } else { &[] };
        let rows = std::iter::once("").chain(offered.iter().copied()).chain([PINNED]).map(|of_it| {
            let role = role.clone();
            Row::new(of_it, kind_words(of_it), move |app: &mut App| {
                let route = of(app, &role);
                app.with(|pinning: &mut Pinning, _| {
                    pinning.0.remove(&role);
                    if of_it == PINNED {
                        pinning.0.insert(role.clone());
                    }
                });
                let route = if of_it == PINNED {
                    Route { family: String::new(), ..route }
                } else {
                    Route { family: of_it.to_string(), model: String::new(), ..route }
                };
                set(app, &role, &route);
            })
            .chosen(of_it == now)
        });
        Menu::new("ai-route-kind", under, rows.collect())
    } else if let Some(role) = role(OF) {
        let route = of(app, &role);
        let Some(offered) = listing(app, &route) else { return false };
        let rows = std::iter::once("").chain(offered.iter().map(String::as_str)).map(|model| {
            let (role, to) = (role.clone(), model.to_string());
            Row::new(model, if model.is_empty() { "Choose a model" } else { model }, move |app: &mut App| {
                let route = Route { model: to.clone(), family: String::new(), ..of(app, &role) };
                set(app, &role, &route);
            })
            .chosen(model == route.model)
        });
        Menu::new("ai-route-model", under, rows.collect())
    } else if let Some(role) = role(THINKS) {
        let now = of(app, &role).effort;
        let rows = std::iter::once("").chain(EFFORTS.iter().copied()).map(|effort| {
            let role = role.clone();
            Row::new(effort, effort_words(effort), move |app: &mut App| {
                let route = Route { effort: effort.to_string(), ..of(app, &role) };
                set(app, &role, &route);
            })
            .chosen(effort == now)
        });
        Menu::new("ai-route-thinks", under, rows.collect())
    } else {
        return false;
    };
    app.menu = Some(menu);
    true
}

/// An input while one of the editors' fields has the keys; none where another's has them, or nobody's.
pub fn takes(app: &mut App, writing: &mut Option<Writing>, input: &Input<'_>) -> Option<bool> {
    let on = writing.as_mut()?;
    let role = on.name.strip_prefix(ID)?.to_string();
    Some(match on.takes(input) {
        Wrote::Nothing => false,
        Wrote::Moved => true,
        Wrote::Done => {
            *writing = None;
            true
        }
        Wrote::Changed => {
            let route = Route { model: on.field.text().to_string(), family: String::new(), ..of(app, &role) };
            set(app, &role, &route);
            true
        }
    })
}
