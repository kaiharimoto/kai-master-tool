//! `core/world/WorldCodec.kt`: a world to and from `world.json`, its log to and from `log.jsonl`, and the paths inside its
//! `files/` made safe.
//!
//! Parity lanes: `world-kept`, `world-address`.

use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};

use super::world::{Board, World, WorldEvent};

/// `WorldCodec.json`.
pub(crate) const JSON: Config = Config {
    ignore_unknown_keys: true,
    is_lenient: true,
    coerce_input_values: true,
    explicit_nulls: false,
    ..Config::DEFAULT
};

/// `WorldCodec.encode(w)`.
///
/// # Errors
///
/// A board's place is no finite number, which kotlinx refuses to write.
pub fn encode(w: &World) -> Result<String, Failure> {
    kotlinx::encode(w, &Config { pretty_print: true, ..JSON })
}

/// `WorldCodec.decode(text)`: none when it is no world at all; a board that will not read is dropped alone.
#[must_use]
pub fn decode(text: Option<&str>) -> Option<World> {
    let text = text.filter(|t| !kotlin::is_blank(t))?;
    kotlinx::decode(text, &JSON).ok().or_else(|| salvage(text))
}

fn salvage(text: &str) -> Option<World> {
    let Ok(Element::Object(root)) = json::parse(text) else { return None };
    let id = root.get("id").and_then(Element::content)?;
    let boards: Vec<Board> = match root.get("boards") {
        Some(Element::Array(items)) => items.iter().filter_map(|b| kotlinx::from_tree(b, &JSON).ok()).collect(),
        _ => Vec::new(),
    };
    let mut rest = Object::default();
    root.entries().filter(|(k, _)| *k != "boards").for_each(|(k, v)| rest.push(k, v.clone()));
    let base: World = kotlinx::from_tree(&Element::Object(rest), &JSON)
        .unwrap_or_else(|_| World::new(id, root.get("title").and_then(Element::content).unwrap_or("World")));
    Some(World { boards, ..base })
}

/// `WorldCodec.line(e)`: one event as a line of `log.jsonl`.
///
/// # Panics
///
/// Never: an event has no number that is not finite.
#[must_use]
pub fn line(e: &WorldEvent) -> String {
    kotlinx::encode(e, &JSON).expect("no decimal in an event")
}

/// `WorldCodec.events(text)`: every event that reads, in order.
#[must_use]
pub fn events(text: Option<&str>) -> Vec<WorldEvent> {
    let lines = kotlin::lines(text.unwrap_or_default());
    lines.into_iter().filter(|l| !kotlin::is_blank(l)).filter_map(|l| kotlinx::decode(l, &JSON).ok()).collect()
}

/// `WorldPaths.MAX_DEPTH`.
pub const MAX_DEPTH: usize = 6;
/// `WorldPaths.MAX_LENGTH`.
pub const MAX_LENGTH: usize = 160;
/// `WorldPaths.LANG_JS`.
pub const LANG_JS: &str = "js";
/// `WorldPaths.LANG_PY`.
pub const LANG_PY: &str = "py";

/// `WorldPaths.safe(raw)`: relative, forward slashes, no `..`, no drive or root, plain characters; or none.
#[must_use]
pub fn safe(raw: &str) -> Option<String> {
    let slashed = kotlin::trim(raw).replace('\\', "/");
    let p = slashed.strip_prefix("./").unwrap_or(&slashed);
    if p.is_empty() || kotlin::length(p) > MAX_LENGTH || p.contains(':') || p.starts_with('/') {
        return None;
    }
    let parts: Vec<&str> = p.split('/').filter(|x| !x.is_empty()).collect();
    let plain = |part: &&str| {
        !part.starts_with('.')
            && part.len() <= 64
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    };
    if parts.is_empty() || parts.len() > MAX_DEPTH || !parts.iter().all(plain) {
        return None;
    }
    Some(parts.join("/"))
}

/// `WorldPaths.lang(path)`: the language a file runs in, none for one that does not run.
#[must_use]
pub fn lang(path: &str) -> Option<&'static str> {
    let ending = path.rsplit_once('.').map_or("", |(_, e)| e);
    match kotlin::lowercase(ending).as_str() {
        "js" | "mjs" => Some(LANG_JS),
        "py" => Some(LANG_PY),
        _ => None,
    }
}
