//! The preview's one way out (`docs/rust/R3.md`, "The card pool"): GET requests to YGOPRODeck for the card pool and
//! its pictures, as the Kotlin app makes them (`YgoProDeckApi`), and nothing else. Every address is held to
//! [`HOSTS`] before a request is made, nothing is ever sent but the request itself, and nothing here can write to a
//! person's cloud: sync is R6's, behind its own gate.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use neue_core::model::card::Card;
use neue_core::remote::card_dto;
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

/// The only hosts a request may go to: YGOPRODeck's card database and its pictures.
pub const HOSTS: [&str; 2] = ["db.ygoprodeck.com", "images.ygoprodeck.com"];

/// The card database's address (`YgoProDeckApi.DEFAULT_BASE_URL`).
pub const BASE_URL: &str = "https://db.ygoprodeck.com/api/v7";

/// The pool with its release data (`YgoProDeckApi.POOL_QUERY`): formats, dates and Genesys points.
pub const POOL_QUERY: &str = "misc=yes&format=genesys";

/// What the preview calls itself to a server: its own name, nothing of the person's.
pub const USER_AGENT: &str = "neue-preview";

/// Why a request was not made or did not succeed.
#[derive(Debug)]
pub enum NetError {
    /// The address is not `https://` to one of [`HOSTS`]; no request was made.
    Refused(String),
    /// The request failed: the network, the server or its status.
    Failed(String),
    /// The answer did not read as what was asked for.
    Unreadable(String),
}

impl std::fmt::Display for NetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NetError::Refused(url) => write!(f, "{url} is not one of the preview's hosts, so it was not asked"),
            NetError::Failed(why) => write!(f, "the request failed: {why}"),
            NetError::Unreadable(why) => write!(f, "the answer did not read: {why}"),
        }
    }
}

/// Whether `url` may be asked: `https://`, one of [`HOSTS`], no user name or password, no port of its own.
pub fn allowed(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    HOSTS.contains(&authority)
}

/// The one agent every request goes through: rustls on aws-lc, the system's own roots, a generous timeout for the pool's
/// answer (tens of megabytes), and no redirect away from what [`allowed`] judged.
fn agent() -> &'static Agent {
    static AGENT: OnceLock<Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        let tls = TlsConfig::builder()
            .provider(TlsProvider::Rustls)
            .root_certs(RootCerts::PlatformVerifier)
            .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
            .build();
        Agent::config_builder()
            .tls_config(tls)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_mins(5)))
            .user_agent(USER_AGENT)
            .build()
            .into()
    })
}

/// The bytes at `url`, if it is allowed.
pub fn get(url: &str) -> Result<Vec<u8>, NetError> {
    if !allowed(url) {
        return Err(NetError::Refused(url.to_string()));
    }
    let mut response = agent().get(url).call().map_err(|e| NetError::Failed(e.to_string()))?;
    response
        .body_mut()
        .with_config()
        .limit(200 * 1024 * 1024)
        .read_to_vec()
        .map_err(|e| NetError::Failed(e.to_string()))
}

/// Every card of the pool, as the Kotlin app reads them: the answer's `data` array, a card at a time. An answer with no
/// cards is an error, so an empty response never replaces a working pool.
pub fn card_pool() -> Result<(Vec<Card>, u64), NetError> {
    let bytes = get(&format!("{BASE_URL}/cardinfo.php?{POOL_QUERY}"))?;
    let cards = cards_of(&bytes)?;
    Ok((cards, bytes.len() as u64))
}

/// The cards in an answer of `cardinfo.php`.
pub fn cards_of(bytes: &[u8]) -> Result<Vec<Card>, NetError> {
    let answer: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| NetError::Unreadable(e.to_string()))?;
    let data = answer["data"].as_array().ok_or_else(|| NetError::Unreadable("no data array".into()))?;
    let cards: Vec<Card> = data
        .iter()
        .map(|card| card_dto::decode(&card.to_string()).map_err(|e| NetError::Unreadable(e.to_string())))
        .collect::<Result<_, _>>()?;
    if cards.is_empty() {
        return Err(NetError::Unreadable("the card database returned no cards".into()));
    }
    Ok(cards)
}

/// The pool's version (`checkDBVer.php`'s first row's `database_version`).
pub fn pool_version() -> Result<String, NetError> {
    let bytes = get(&format!("{BASE_URL}/checkDBVer.php"))?;
    let rows: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| NetError::Unreadable(e.to_string()))?;
    rows[0]["database_version"]
        .as_str()
        .filter(|v| !neue_core::kotlin::trim(v).is_empty())
        .map(str::to_string)
        .ok_or_else(|| NetError::Unreadable("the version request named no version".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_preview_s_hosts_over_https_are_asked() {
        assert!(allowed("https://db.ygoprodeck.com/api/v7/cardinfo.php?misc=yes"));
        assert!(allowed("https://images.ygoprodeck.com/images/cards_small/900000001.jpg"));
        for refused in [
            "http://db.ygoprodeck.com/api/v7/cardinfo.php",
            "https://db.ygoprodeck.com.evil.example/",
            "https://user@db.ygoprodeck.com/",
            "https://db.ygoprodeck.com:8443/",
            "https://drive.google.com/",
            "file:///etc/passwd",
            "https://example.com/?https://db.ygoprodeck.com/",
        ] {
            assert!(!allowed(refused), "{refused}");
            assert!(matches!(get(refused), Err(NetError::Refused(_))), "{refused}");
        }
    }

    #[test]
    fn an_answer_with_no_cards_never_replaces_a_pool() {
        assert!(matches!(cards_of(br#"{"data":[]}"#), Err(NetError::Unreadable(_))));
        assert!(matches!(cards_of(b"not json"), Err(NetError::Unreadable(_))));
    }
}
