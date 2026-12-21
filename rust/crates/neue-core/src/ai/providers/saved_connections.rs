//! `core/ai/providers/SavedConnections.kt`: what setup reuses of the connections already made. A saved compatible
//! connection is a preset of the person's own, a key already given for a service is offered again, and setting a
//! connection up again replaces it. Keys are never here: whether a connection has one is asked of the caller.
//!
//! Parity lane: `ai-providers`.

use crate::kotlin;
use crate::stored::generated::AiConnection;

use super::providers;

/// `SavedConnections.address(url)`: an address as a service is known by it, no trailing slash, the scheme and host in
/// lower case.
#[must_use]
pub fn address(url: Option<&str>) -> String {
    let Some(url) = url else { return String::new() };
    let t = kotlin::trim(url).trim_end_matches('/');
    let cut = match t.find("://") {
        None => 0,
        Some(at) => t[at + 3..].find('/').map_or(t.len(), |end| end + at + 3),
    };
    format!("{}{}", kotlin::lowercase(&t[..cut]), &t[cut..])
}

/// `SavedConnections.sameService(c, provider, baseUrl)`: whether `c` reaches the same service, the address counting
/// only where the person types it.
#[must_use]
pub fn same_service(c: &AiConnection, provider: &str, base_url: Option<&str>) -> bool {
    if c.provider != provider {
        return false;
    }
    let typed = providers::by_id(Some(provider)).map_or(base_url.is_some(), providers::typed_address);
    !typed || address(c.base_url.as_deref()) == address(base_url)
}

/// `SavedConnections.presets(connections)`: the person's own compatible services, once each, newest first.
#[must_use]
pub fn presets(connections: &[AiConnection]) -> Vec<AiConnection> {
    let mut seen: Vec<(String, String)> = Vec::new();
    let mut out = Vec::new();
    for c in connections.iter().rev() {
        if c.provider != providers::COMPATIBLE.id || c.base_url.as_deref().is_none_or(kotlin::is_blank) {
            continue;
        }
        let key = (address(c.base_url.as_deref()), kotlin::lowercase(kotlin::trim(&c.label)));
        if !seen.contains(&key) {
            seen.push(key);
            out.push(c.clone());
        }
    }
    out
}

/// `SavedConnections.keyFrom(connections, provider, baseUrl, hasKey)`: the newest saved connection whose key serves
/// the service.
#[must_use]
pub fn key_from<'a>(
    connections: &'a [AiConnection],
    provider: &str,
    base_url: Option<&str>,
    has_key: impl Fn(&AiConnection) -> bool,
) -> Option<&'a AiConnection> {
    connections.iter().rev().find(|c| same_service(c, provider, base_url) && has_key(c))
}

/// `SavedConnections.replaced(connections, new)`: the saved connection a new one replaces, the same service, name and
/// model.
#[must_use]
pub fn replaced<'a>(connections: &'a [AiConnection], new: &AiConnection) -> Option<&'a AiConnection> {
    connections.iter().find(|c| {
        same_service(c, &new.provider, new.base_url.as_deref())
            && kotlin::equals_ignore_case(kotlin::trim(&c.label), kotlin::trim(&new.label))
            && c.model == new.model
    })
}
