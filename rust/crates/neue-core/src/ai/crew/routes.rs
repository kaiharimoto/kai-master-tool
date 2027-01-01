//! `core/ai/crew/Routes.kt`: which model each kind of agent runs on: a preset, or the person's own routes by role. What is
//! kept (`RoutePrefs`, `Route`) and how it is read safely are the stored preferences' ([`crate::stored`]).
//!
//! Parity lane: `crew-routes`.

use super::agent_role::{ADVISOR, AgentRole, SCOUT, WORKER, advisor, scout, worker};
use crate::ai::first_max;
use crate::ai::providers::prices::{self, Price};
use crate::ai::providers::providers::{self, Wire};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure, Map};
use crate::stored::generated::{AiConnection, Route, RoutePrefs};

/// `Routes.SAME`: every agent on the panel's connection and model.
pub const SAME: &str = "same";
/// `Routes.BALANCED`.
pub const BALANCED: &str = "balanced";
/// `Routes.BEST`.
pub const BEST: &str = "best";
/// `Routes.CHEAPEST`.
pub const CHEAPEST: &str = "cheapest";
/// `Routes.CUSTOM`: the person's own.
pub const CUSTOM: &str = "custom";
/// `Routes.PRESETS`.
pub const PRESETS: &[&str] = &[SAME, BALANCED, BEST, CHEAPEST, CUSTOM];
/// `Routes.ROLES`: the roles a route is chosen for.
pub const ROLES: &[&str] = &[SCOUT, WORKER, ADVISOR];
/// `Routes.FAMILIES`.
pub const FAMILIES: &[&str] = &["haiku", "sonnet", "opus", "fable"];
/// `Routes.EFFORTS`.
pub const EFFORTS: &[&str] = &["low", "medium", "high", "xhigh", "max"];
/// `Routes.FAMILY_PROVIDERS`: the providers whose model lists hold Claude's families.
pub const FAMILY_PROVIDERS: &[&str] = &["anthropic", "claude-code", "openrouter"];
/// `Routes.NOT_HERE`: a route's connection is not set up on this device.
pub const NOT_HERE: &str = "its own connection is not set up on this device: the panel's instead";
/// `Routes.SEEN_PATH`: what each role's route resolved to the last time the person started a profile, on this desk alone.
pub const SEEN_PATH: &str = "run/routes-seen.json";

/// `Route()`: the panel's own connection and model.
#[must_use]
pub fn panels() -> Route {
    of("", "")
}

fn of(family: &str, effort: &str) -> Route {
    Route { connection: String::new(), family: family.to_string(), model: String::new(), effort: effort.to_string() }
}

/// `Routes.roleOf(name)`: a role among [`ROLES`]; never a way to start one.
#[must_use]
pub fn role_of(name: &str) -> Option<AgentRole> {
    match name {
        SCOUT => Some(scout()),
        WORKER => Some(worker()),
        ADVISOR => Some(advisor()),
        _ => None,
    }
}

impl RoutePrefs {
    /// `custom()`: the person's own routes, started from what they had.
    #[must_use]
    pub fn custom(&self) -> Self {
        if self.preset == CUSTOM {
            return self.clone();
        }
        let roles = ROLES.iter().map(|role| ((*role).to_string(), route_for(self, role)));
        Self { preset: CUSTOM.to_string(), roles: Map(roles.filter(|(_, r)| *r != panels()).collect()) }
    }

    /// `withRole(role, route)`: a role's route edited, kept clean; one reset to the panel's is dropped.
    #[must_use]
    pub fn with_role(&self, role: &str, route: Route) -> Self {
        if !ROLES.contains(&role) {
            return self.clone();
        }
        let mut roles = self.roles.0.clone();
        match roles.iter_mut().find(|(r, _)| r == role) {
            Some((_, was)) => *was = route,
            None => roles.push((role.to_string(), route)),
        }
        let mut clean = Self { preset: CUSTOM.to_string(), roles: Map(roles) }.sanitised();
        clean.roles.0.retain(|(r, route)| r != role || *route != panels());
        clean
    }
}

/// `replaceFirstChar(Char::titlecase)`: a role's or a family's name with its first letter a capital.
#[must_use]
pub fn capital(word: &str) -> String {
    let first = word.chars().next().map_or(0, char::len_utf8);
    format!("{}{}", kotlin::uppercase(&word[..first]), &word[first..])
}

/// `Routes.roleWords(role)`.
#[must_use]
pub fn role_words(role: &str) -> &str {
    match role {
        SCOUT => "Scouts (agents that look things up)",
        WORKER => "Workers (agents that write)",
        ADVISOR => "Advisors (consulted on hard calls)",
        _ => role,
    }
}

/// `Routes.routeWords(route)`: what a run will resolve it to.
#[must_use]
pub fn route_words(route: &Route) -> String {
    let on = if kotlin::is_blank(&route.connection) {
        "the panel's connection".to_string()
    } else {
        format!("connection '{}'", route.connection)
    };
    let model = if !kotlin::is_blank(&route.model) {
        route.model.clone()
    } else if !kotlin::is_blank(&route.family) {
        format!("the newest {}", capital(&route.family))
    } else {
        "its own model".to_string()
    };
    let thinking = if kotlin::is_blank(&route.effort) { String::new() } else { format!(", thinking {}", route.effort) };
    format!("{model} on {on}{thinking}")
}

/// `Routes.words(preset)`.
#[must_use]
pub fn words(preset: &str) -> &str {
    match preset {
        SAME => "Same as the panel",
        BALANCED => "Balanced: scouts and workers on the newest Haiku, advisors on the newest Opus",
        BEST => "Best: scouts and workers on the newest Sonnet, advisors on the newest Fable",
        CHEAPEST => "Cheapest: scouts and workers on the newest Haiku, advisors on the newest Sonnet",
        CUSTOM => "Your own",
        _ => preset,
    }
}

/// `Routes.routeFor(prefs, role)`.
#[must_use]
pub fn route_for(prefs: &RoutePrefs, role: &str) -> Route {
    match (prefs.preset.as_str(), role) {
        (BALANCED, ADVISOR) => of("opus", "high"),
        (BEST, ADVISOR) => of("fable", "high"),
        (BEST, _) => of("sonnet", "low"),
        (CHEAPEST, ADVISOR) => of("sonnet", ""),
        (BALANCED | CHEAPEST, _) => of("haiku", "low"),
        (CUSTOM, _) => prefs.roles.0.iter().find(|(r, _)| r == role).map_or_else(panels, |(_, route)| route.clone()),
        _ => panels(),
    }
}

/// `Resolved`: what a route comes to now.
#[derive(Debug, Clone, PartialEq)]
pub enum Resolved {
    /// A connection and the model on it.
    To(Box<To>),
    /// Why it comes to nothing: never a guess at a model.
    Not(String),
}

/// `Resolved.To`.
#[derive(Debug, Clone, PartialEq)]
pub struct To {
    /// The connection.
    pub connection: AiConnection,
    /// The model; empty for the connection's default.
    pub model: String,
    /// The effort; empty for the role's own.
    pub effort: String,
    /// The model's list price, when known.
    pub price: Option<&'static Price>,
    /// What is to be said beside it.
    pub note: String,
}

impl To {
    /// `words`.
    #[must_use]
    pub fn words(&self) -> String {
        let model = if kotlin::is_blank(&self.model) { "the connection's default" } else { &self.model };
        let price = self.price.map_or_else(
            || "price unknown".to_string(),
            |p| {
                let dollars = kotlin::double_to_string;
                format!("${}/${} per million tokens", dollars(p.input), dollars(p.output))
            },
        );
        let note = if kotlin::is_blank(&self.note) { String::new() } else { format!(" \u{b7} {}", self.note) };
        format!("{model} \u{b7} {price}{note}")
    }
}

fn named(on: &AiConnection) -> &str {
    if kotlin::is_blank(&on.label) { &on.provider } else { &on.label }
}

fn price(on: &AiConnection, model: &str) -> Option<&'static Price> {
    prices::of_connection(&on.provider, on.base_url.as_deref(), model)
}

/// `Routes.resolve(route, connections, panel, live)`: its connection, the panel's when it names none or one not set up
/// here, and its model: pinned, or the newest of its family in the connection's own list.
#[must_use]
pub fn resolve(
    route: &Route,
    connections: &[AiConnection],
    panel: Option<&AiConnection>,
    live: &dyn Fn(&AiConnection) -> Option<Vec<String>>,
) -> Resolved {
    let names_one = !kotlin::is_blank(&route.connection);
    let own = connections.iter().find(|c| names_one && c.id == route.connection);
    let note = if names_one && own.is_none() { NOT_HERE } else { "" };
    let Some(on) = own.or(panel) else { return Resolved::Not("No connection is set up.".to_string()) };
    let to = |model: &str, note: String| {
        Resolved::To(Box::new(To {
            connection: on.clone(),
            model: model.to_string(),
            effort: route.effort.clone(),
            price: price(on, model),
            note,
        }))
    };
    if !kotlin::is_blank(&route.model) {
        return to(&route.model, note.to_string());
    }
    if kotlin::is_blank(&route.family) {
        return to(&on.model, note.to_string());
    }
    let list = live(on);
    if let Some(found) = list.as_ref().and_then(|l| newest(l, &route.family)) {
        return to(found, note.to_string());
    }
    if FAMILY_PROVIDERS.contains(&on.provider.as_str()) {
        return Resolved::Not(if list.is_none() {
            format!("The models {} offers could not be read, so the newest {} is not known.", named(on), route.family)
        } else {
            format!("{} offers no {} model.", named(on), route.family)
        });
    }
    // A family is Claude's: on another maker's connection its own model stands in, said.
    let instead = no_family(on, &route.family);
    to(&on.model, if note.is_empty() { instead } else { format!("{note}; {instead}") })
}

/// `Routes.noFamily(on, family)`.
#[must_use]
pub fn no_family(on: &AiConnection, family: &str) -> String {
    let own = if kotlin::is_blank(&on.model) { "its default" } else { &on.model };
    format!("{} offers no {}: its own model ({own}) instead", named(on), capital(family))
}

/// `Routes.inCampaign(route, step, pinned)`: inside a campaign its order decides the connection, and a pinned model wins.
#[must_use]
pub fn in_campaign(route: &Route, step: &AiConnection, pinned: &str) -> Route {
    let own = kotlin::is_blank(pinned);
    Route {
        connection: step.id.clone(),
        model: if own { route.model.clone() } else { pinned.to_string() },
        family: if own { route.family.clone() } else { String::new() },
        effort: route.effort.clone(),
    }
}

/// `Routes.onDevice(route, role, deviceConnections)`: this device's own connection for a role.
#[must_use]
pub fn on_device(route: &Route, role: &str, device_connections: &[(String, String)]) -> Route {
    let own = device_connections.iter().find(|(r, _)| r == role);
    own.map_or_else(|| route.clone(), |(_, id)| Route { connection: id.clone(), ..route.clone() })
}

fn pieces(id: &str) -> Vec<String> {
    kotlin::lowercase(id).split(['-', '.', '_', ':', '/']).map(str::to_string).collect()
}

fn digits(text: &str) -> bool {
    text.encode_utf16().all(kotlin::is_digit)
}

/// The version numbers after the family's name; a date (eight digits) is not one.
fn version(id: &str, family: &str) -> [i32; 3] {
    let parts = pieces(id);
    let after = parts.iter().skip_while(|p| *p != family).skip(1);
    let mut numbers = after
        .take_while(|p| (1..=3).contains(&kotlin::length(p)) && digits(p))
        .map(|p| kotlin::to_int_or_null(p).unwrap_or(0));
    [(); 3].map(|()| numbers.next().unwrap_or(0))
}

fn dated(id: &str) -> bool {
    id.split('-').any(|p| kotlin::length(p) == 8 && digits(p))
}

/// `Routes.newest(models, family)`: the highest version, an undated id above a dated one of the same version.
#[must_use]
pub fn newest<'a>(models: &'a [String], family: &str) -> Option<&'a str> {
    let family = kotlin::lowercase(family);
    let of_it = models.iter().map(String::as_str).filter(|m| pieces(m).contains(&family));
    first_max(of_it, |m| (version(m, &family), !dated(m)))
}

/// `Spend.isPlan(provider)`, borrowed: whether runs on a provider go through a plan's command-line app.
#[must_use]
pub fn is_plan(provider: &str) -> bool {
    providers::by_id(Some(provider)).is_some_and(|p| matches!(p.wire, Wire::ClaudeCli | Wire::CodexCli))
}

/// `Routes.budgetable(panel, routes)`: whether a dollar budget may be counted (every model priced), and whether a plan's app
/// is anywhere in the crew.
#[must_use]
pub fn budgetable(panel: &AiConnection, routes: &[Resolved]) -> (bool, bool) {
    budgetable_where(panel, routes, &|_| false)
}

/// The same where `by_key` says of a plan's app that an API key pays for what it runs: Claude Code states what that cost, and what Codex used is priced
/// by its model, where that has a price.
#[must_use]
pub fn budgetable_where(
    panel: &AiConnection,
    routes: &[Resolved],
    by_key: &dyn Fn(&AiConnection) -> bool,
) -> (bool, bool) {
    let plan = |on: &AiConnection| is_plan(&on.provider) && !by_key(on);
    let stated = |on: &AiConnection, model: &str| {
        let model = if model.is_empty() { &on.model } else { model };
        let known = || on.provider != providers::CODEX.id || prices::of("openai", model).is_some();
        is_plan(&on.provider) && by_key(on) && known()
    };
    let to = || {
        routes.iter().filter_map(|r| match r {
            Resolved::To(to) => Some(to),
            Resolved::Not(_) => None,
        })
    };
    let priced = (stated(panel, &panel.model) || price(panel, &panel.model).is_some())
        && to().all(|t| t.price.is_some() || stated(&t.connection, &t.model));
    (priced, plan(panel) || to().any(|t| plan(&t.connection)))
}

/// A profile's name to each role's model.
pub type Seen = Map<String, Map<String, String>>;

const SEEN: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// `Routes.readSeen(text)`.
#[must_use]
pub fn read_seen(text: Option<&str>) -> Seen {
    text.and_then(|t| kotlinx::decode(t, &SEEN).ok()).unwrap_or_default()
}

/// `Routes.writeSeen(seen)`.
///
/// # Errors
///
/// Never, for what this map holds.
pub fn write_seen(seen: &Seen) -> Result<String, Failure> {
    kotlinx::encode(seen, &SEEN)
}

/// `Routes.changed(seen, profile, now)`: the roles whose model is not what it was: role, then, now.
#[must_use]
pub fn changed(seen: &Seen, profile: &str, now: &[(String, String)]) -> Vec<(String, String, String)> {
    let Some((_, then)) = seen.0.iter().find(|(p, _)| p == profile) else { return Vec::new() };
    now.iter()
        .filter_map(|(role, model)| {
            let (_, was) = then.0.iter().find(|(r, was)| r == role && was != model)?;
            Some((role.clone(), was.clone(), model.clone()))
        })
        .collect()
}
