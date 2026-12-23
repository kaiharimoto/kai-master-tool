//! `core/world/apps/AppCodec.kt`: an app's manifest and state to and from disk: a newer build's keys skipped, a broken
//! manifest salvaged to its slug and name, an unreadable state set aside.
//!
//! Parity lane: `world-apps`.

use crate::ai::take;
use crate::ai::web::untrusted;
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::world::desk::app_ref::is_slug;
use crate::world::desk::geometry::{DeskSize, at_least, at_most};
use crate::world::world_codec::JSON;

use super::app_limits::{CODE, DESCRIPTION, NAME, STATE};
use super::app_manifest::AppManifest;

/// `AppPaths.ROOT`.
pub const ROOT: &str = "apps";
/// `AppPaths.MANIFEST`.
pub const MANIFEST: &str = "app.json";
/// `AppPaths.CODE`.
pub const CODE_FILE: &str = "main.js";
/// `AppPaths.STATE`.
pub const STATE_FILE: &str = "state.json";
/// `AppPaths.BROKEN`.
pub const BROKEN: &str = "state.broken.json";
/// `AppPaths.PREVIOUS`.
pub const PREVIOUS: &str = "state.prev.json";
/// `AppPaths.VERSIONS`.
pub const VERSIONS: &str = "versions";

/// `AppPaths.dir(slug)`, under the world's folder.
#[must_use]
pub fn dir(slug: &str) -> String {
    format!("{ROOT}/{slug}")
}

/// `AppPaths.manifest(slug)`.
#[must_use]
pub fn manifest_path(slug: &str) -> String {
    format!("{}/{MANIFEST}", dir(slug))
}

/// `AppPaths.code(slug)`.
#[must_use]
pub fn code_path(slug: &str) -> String {
    format!("{}/{CODE_FILE}", dir(slug))
}

/// `AppPaths.state(slug)`.
#[must_use]
pub fn state_path(slug: &str) -> String {
    format!("{}/{STATE_FILE}", dir(slug))
}

/// `AppPaths.version(slug, n)`.
#[must_use]
pub fn version_path(slug: &str, n: i32) -> String {
    format!("{}/{VERSIONS}/{n}.js", dir(slug))
}

/// `StateRead`: what a stored state came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateRead {
    /// None yet: `init` is run.
    Fresh,
    /// A state.
    Ok(String),
    /// One that will not read, and why: set aside, never lost.
    Broken(String),
}

/// `encode(m)`.
///
/// # Errors
///
/// A size that is no finite number, which kotlinx refuses to write.
pub fn encode(m: &AppManifest) -> Result<String, Failure> {
    kotlinx::encode(m, &Config { pretty_print: true, ..JSON })
}

/// `decode(text, folder)`: the folder's name is the slug whatever the file says; none when it is no slug.
#[must_use]
pub fn decode(text: Option<&str>, folder: &str) -> Option<AppManifest> {
    if !is_slug(folder) {
        return None;
    }
    let read = text
        .filter(|t| !kotlin::is_blank(t))
        .map_or_else(|| AppManifest::new(folder), |t| kotlinx::decode(t, &JSON).unwrap_or_else(|_| salvage(t, folder)));
    Some(sane(&AppManifest { slug: folder.to_string(), ..read }))
}

fn salvage(text: &str, folder: &str) -> AppManifest {
    let root = match json::parse(text) {
        Ok(Element::Object(o)) => o,
        _ => Object::default(),
    };
    let word = |k: &str| match root.get(k) {
        Some(Element::Primitive { content, .. }) => Some(content.clone()),
        _ => None,
    };
    let plain = AppManifest::new(folder);
    AppManifest {
        name: word("name").unwrap_or_else(|| folder.to_string()),
        kind: word("kind").unwrap_or_else(|| plain.kind.clone()),
        description: word("description").unwrap_or_default(),
        ..plain
    }
}

/// `sane(m)`: a clean one-line name and description, a size in bounds, a version of at least 1.
#[must_use]
pub fn sane(m: &AppManifest) -> AppManifest {
    let or = |text: String, other: &str| if text.is_empty() { other.to_string() } else { text };
    let held = |x: f64, other: f64| if x.is_finite() { at_most(at_least(x, 1.0), 4_000.0) } else { other };
    AppManifest {
        name: or(clean_name(&m.name), &m.slug),
        description: take(&one_line(&m.description), DESCRIPTION),
        size: DeskSize::new(held(m.size.w, 480.0), held(m.size.h, 360.0)),
        version: m.version.max(1),
        kind: or(take(&kotlin::lowercase(kotlin::trim(&m.kind)), 32), "viewer"),
        ..m.clone()
    }
}

/// `cleanName(name)`: a name as a title bar may show it.
#[must_use]
pub fn clean_name(name: &str) -> String {
    kotlin::trim(&take(&one_line(name), NAME)).to_string()
}

/// The first line that is not blank, without what cannot be seen or turns the writing about.
fn one_line(s: &str) -> String {
    let seen = |c: &char| {
        !matches!(
            c,
            '\0'..='\u{1f}' | '\u{7f}'..='\u{9f}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
        )
    };
    let line = kotlin::lines(s).into_iter().find(|l| !kotlin::is_blank(l)).unwrap_or_default();
    kotlin::trim(&line.chars().filter(seen).collect::<String>()).to_string()
}

/// `slugOf(name)`: lower case letters and digits, words joined by `-`, at most 32.
#[must_use]
pub fn slug_of(name: &str) -> String {
    let low = kotlin::lowercase(name);
    let words = low.split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit())).filter(|w| !w.is_empty());
    let joined = words.collect::<Vec<_>>().join("-");
    let cut = take(&joined, 32);
    let slug = cut.trim_end_matches('-');
    if slug.is_empty() { "app".to_string() } else { slug.to_string() }
}

/// `codeProblem(code)`: why it cannot be an app's.
#[must_use]
pub fn code_problem(code: &str) -> Option<String> {
    let length = kotlin::length(code);
    if kotlin::is_blank(code) {
        Some("an app's code is empty".to_string())
    } else if length > CODE {
        Some(format!("an app's code holds at most {} KB (this is {} KB)", CODE / 1024, length / 1024))
    } else {
        None
    }
}

/// `readState(text)`. Kotlin ends the last of its refusals with kotlinx's own words, which are left out here.
#[must_use]
pub fn read_state(text: Option<&str>) -> StateRead {
    let Some(text) = text.filter(|t| !kotlin::is_blank(t)) else { return StateRead::Fresh };
    if kotlin::length(text) > STATE {
        StateRead::Broken(format!("the state is over {} KB", STATE / 1024))
    } else if json::parse(text).is_ok() {
        StateRead::Ok(text.to_string())
    } else {
        StateRead::Broken("the state is not JSON".to_string())
    }
}

/// `forAi(m, state)`: an app's state as Ai reads it back, in the envelope outside text gets.
#[must_use]
pub fn for_ai(m: &AppManifest, state: &str) -> String {
    untrusted::wrap(&format!("app {} v{} state.json", m.slug, m.version), state)
}

/// `stateProblem(json)`: why a state an app returned cannot be kept.
#[must_use]
pub fn state_problem(json: &str) -> Option<String> {
    let length = kotlin::length(json);
    (length > STATE).then(|| {
        format!(
            "the state would be {} KB; an app keeps at most {} KB \u{2014} read knowledge through ygo.knowledge rather than keeping it",
            length / 1024,
            STATE / 1024
        )
    })
}
