//! What one kind of agent runs on (`RouteEditor.kt`), in the crew's start and in Settings: a connection, its model — a family of
//! Claude's where the connection offers them, else one by its id — and its thinking. Only the person's hand changes it.

use std::collections::HashSet;

use neue_core::ai::crew::routes::{self, EFFORTS, FAMILIES, FAMILY_PROVIDERS};
use neue_core::kotlin;
use neue_core::stored::generated::{AiConnection, Route};
use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;

use crate::desk::Input;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{App, Drawn, Held, Menu, Row};

/// What each of a route's menus and its field begin with, then the role.
const ON: &str = "ai:route:on:";
const KIND: &str = "ai:route:kind:";
const THINKS: &str = "ai:route:thinks:";
const ID: &str = "ai:route:id:";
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

/// None of the roles is being pinned, as an editor opens.
pub fn afresh(app: &mut App) {
    app.with(|pinning: &mut Pinning, _| *pinning = Pinning::default());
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

/// The editor of what `role` runs on. The connection's own list of models is not asked for here yet, so one is chosen by its
/// id.
pub fn draw(kit: &Kit, app: &App, role: &str, writing: Option<&Writing>) -> Node {
    let route = of(app, role);
    let menu = |words: &str, of: &str, says: &str| {
        kit.choice_menu(words).pressing(Press::labelled(format!("{of}{role}"), says))
    };
    let kind = kind(app, role, &route);
    let row = vec![
        menu(&connection_words(app, &route.connection), ON, "connection"),
        menu(&kind_words(&kind), KIND, "model"),
        menu(&effort_words(&route.effort), THINKS, "thinking"),
    ];
    let mut parts = vec![kit.label(routes::role_words(role), false), Node::row(kit.px(6.0), Bias::CENTER, row)];
    if kind == PINNED {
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
