//! The preview's one way out (`docs/rust/R3.md`, "The card pool"): GET requests to YGOPRODeck for the card pool and
//! its pictures, as the Kotlin app makes them (`YgoProDeckApi`), and for the tournament lists somebody asked for
//! (`YgoProDeckDecks`), to Yugipedia for the Forbidden & Limited lists (`BanlistCenter`), to GitHub for the preview's own
//! releases ([`releases`]), to Hugging Face for the speech model somebody asked for ([`speech`]), and nothing else. On Android the system's trust is
//! asked through the platform verifier's Java component ([`init_android`], `docs/rust/R5.md`). Every address is held to
//! [`HOSTS`] before a request is made, and nothing is ever sent but the request itself. An installer alone is asked of a
//! host outside that list, where GitHub sends a request for one of the preview's own on to ([`releases::installer`]).
//!
//! Beside that way out, a sync goes to the one place the person chose ([`places`]), and writes there only when no Kotlin app
//! has used it (`neue_core::sync::own_place`); and a sign-in there comes back to this device alone ([`sign_in`]). Through none,
//! two people on one network duel at a table ([`table`]), friends come in at the Lounge's door on this computer
//! ([`lounge_door`]), to which Cloudflare's own program carries an address ([`tunnel`]), and the app answers whoever it let in
//! at a door of its own ([`door`]). A second start of the app asks the open one for its window ([`second_start`]). The person may ask whether that address of theirs is answered ([`knock`]).
//!
//! A course is read in the person's own browser ([`browser`]), which asks the course's site itself: this crate speaks to that
//! browser alone, on this computer.

mod alive;
pub mod browser;
pub mod door;
pub mod door_relay;
mod ends;
mod first;
pub mod handles;
pub mod identity;
pub mod knock;
mod line;
pub mod live;
pub mod lounge_door;
pub mod phone_link;
pub mod places;
#[cfg(test)]
#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;
pub mod releases;
pub mod remote_server;
pub mod second_start;
pub mod sign_in;
pub mod speech;
pub mod table;
pub mod tunnel;
pub mod ws;

use std::io::Read;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use neue_core::ai::wire::unreachable::{self, Fault};
use neue_core::data::pool_sync::PoolVersion;
use neue_core::model::card::Card;
use neue_core::remote::card_dto;
use neue_core::sync::web_dav_store::wait_ms;
use neue_core::update::download;
use ureq::Agent;
use ureq::config::AutoHeaderValue;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

/// Whether the port `authority` names is one, where it names any. An address is taken with one that does not read, and would be asked
/// at its scheme's own port instead: a key sent to something else on that computer.
fn port_reads(authority: &ureq::http::uri::Authority) -> bool {
    let named = authority.as_str().rsplit(['@', ']']).next().and_then(|host| host.rsplit_once(':'));
    named.is_none_or(|(_, port)| port.is_empty() || port.parse::<u16>().is_ok())
}

/// The only hosts anything may be asked of: YGOPRODeck's card database, its pictures and its tournament lists, and
/// Yugipedia's lists. GitHub is asked for the preview's own releases and nothing else ([`releases`]).
pub const HOSTS: [&str; 4] = ["db.ygoprodeck.com", "images.ygoprodeck.com", "ygoprodeck.com", "yugipedia.com"];

/// The card database's address (`YgoProDeckApi.DEFAULT_BASE_URL`).
pub const BASE_URL: &str = "https://db.ygoprodeck.com/api/v7";

/// The pool with its release data (`YgoProDeckApi.POOL_QUERY`): formats, dates and Genesys points.
pub const POOL_QUERY: &str = "misc=yes&format=genesys";

/// What the preview calls itself to a server: its own name, nothing of the person's.
pub const USER_AGENT: &str = neue_core::edition::THIS.agent;

/// Why a request was not made or did not succeed.
#[derive(Debug)]
pub enum NetError {
    /// The address is not `https://` to one of [`HOSTS`]; no request was made.
    Refused(String),
    /// The request failed on its way.
    Failed(String),
    /// The server answered with an error's status.
    Status(u16),
    /// The answer did not read as what was asked for.
    Unreadable(String),
    /// The server sent the request on to another address, which was not asked.
    Moved(String),
    /// What was done with the answer could not go on: why.
    Stopped(String),
}

impl NetError {
    /// Whether nobody answered: another time, on another network, the same may be had.
    #[must_use]
    pub fn on_the_way(&self) -> bool {
        matches!(self, NetError::Failed(_) | NetError::Status(500..))
    }
}

impl std::fmt::Display for NetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NetError::Refused(url) => write!(f, "{url} is not one of this app's hosts, so it was not asked"),
            NetError::Failed(why) => write!(f, "the request failed: {why}"),
            NetError::Status(code) => write!(f, "the request failed: http status: {code}"),
            NetError::Unreadable(why) => write!(f, "the answer did not read: {why}"),
            NetError::Moved(_) => write!(f, "the server sent the request on to another address"),
            NetError::Stopped(why) => write!(f, "{why}"),
        }
    }
}

/// Whether `url` may be asked: `https://`, one of [`HOSTS`], no user name or password, no port of its own.
pub fn allowed(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority == releases::HOST { releases::allowed(url) } else { HOSTS.contains(&authority) }
}

/// Who is trusted: rustls on aws-lc, by the system's own roots.
fn trust() -> TlsConfig {
    TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .root_certs(RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .build()
}

/// The one agent every request goes through: rustls on aws-lc, the system's own roots, a generous timeout for the pool's
/// answer (tens of megabytes), and no redirect away from what [`allowed`] judged.
fn agent() -> &'static Agent {
    static AGENT: OnceLock<Agent> = OnceLock::new();
    AGENT.get_or_init(|| agent_for(Duration::from_mins(5), SILENCE, AutoHeaderValue::Default))
}

/// An agent whose requests take `longest` at the most and wait `silence` for each next piece, and say as `packed` has it that an answer may come packed (B1595).
fn agent_for(longest: Duration, silence: Duration, packed: AutoHeaderValue) -> Agent {
    let config = Agent::config_builder()
        .tls_config(trust())
        .max_redirects(0)
        .timeout_global(Some(longest))
        .timeout_resolve(Some(REACH))
        .timeout_connect(Some(REACH))
        .timeout_per_read(Some(silence))
        .accept_encoding(packed)
        .user_agent(USER_AGENT)
        .build();
    connects(config)
}

/// An agent that goes to the first address of a name that answers ([`first`]).
fn connects(config: ureq::config::Config) -> Agent {
    Agent::with_parts(config, first::connector(), ureq::unversioned::resolver::DefaultResolver::default())
}

/// How long a server is looked for (`HttpClientFactory.CONNECT_TIMEOUT_MS`): a network that swallows what is sent, as one does
/// that wants a page of its own clicked first, would otherwise hold a request, and the picture behind it, for the whole five
/// minutes.
const REACH: Duration = Duration::from_secs(30);

/// How long a server may say nothing in the middle of an answer, or before it (B1853): a line that is open and carries no more held the cards,
/// or a picture's turn, for the whole five minutes.
const SILENCE: Duration = Duration::from_secs(30);

/// The most an answer may be, unpacked: the pool is about thirty megabytes, so this is room to grow, not a limit it meets.
const MOST: u64 = 200 * 1024 * 1024;

/// What is read from the network at a time (`YgoProDeckApi.CHUNK`).
const CHUNK: usize = 64 * 1024;

/// The bytes at `url`, if it is allowed.
pub fn get(url: &str) -> Result<Vec<u8>, NetError> {
    get_reporting(url, &mut |_| {})
}

/// The bytes at `url`, if it is allowed, with how many have arrived told after each piece read.
pub fn get_reporting(url: &str, on_bytes: &mut dyn FnMut(i64)) -> Result<Vec<u8>, NetError> {
    answered(url, on_bytes).map(|answer| answer.bytes).map_err(|missed| missed.why)
}

/// Why the bytes did not come, and how long the server asked to be left alone, where it said so.
#[derive(Debug)]
pub struct Missed {
    /// Why.
    pub why: NetError,
    /// `Retry-After`, as [`wait_ms`] reads it.
    pub wait: Option<Duration>,
}

impl From<NetError> for Missed {
    fn from(why: NetError) -> Self {
        Missed { why, wait: None }
    }
}

/// The bytes at `url`, if it is allowed, or for how long the server wants not to be asked.
pub fn get_or_wait(url: &str) -> Result<Vec<u8>, Missed> {
    answered(url, &mut |_| {}).map(|answer| answer.bytes)
}

/// What a server answered: its status and its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// The HTTP status, a success: anything else is an error.
    pub status: u16,
    /// The body.
    pub bytes: Vec<u8>,
}

/// Takes each piece of an answer with the byte of the file it begins at; an error, in its own words, ends the request.
pub type OnPiece<'a> = &'a mut dyn FnMut(u64, &[u8]) -> Result<(), String>;

/// The status and the bytes at `url`, if it is allowed, with how many bytes have arrived told after each piece read.
pub fn answered(url: &str, on_bytes: &mut dyn FnMut(i64)) -> Result<Answer, Missed> {
    if !allowed(url) {
        return Err(NetError::Refused(url.to_string()).into());
    }
    let (mut bytes, mut said) = (Vec::new(), Said::default());
    let status = asked(url, (None, None), &mut said, &mut |_, piece| {
        bytes.extend_from_slice(piece);
        on_bytes(i64::try_from(bytes.len()).unwrap_or(i64::MAX));
        Ok(())
    })
    .map_err(|why| Missed { why, wait: said.wait })?;
    Ok(Answer { status, bytes })
}

/// What is at an address, and when it says that last changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed {
    /// It.
    pub bytes: Vec<u8>,
    /// The server's own word for when; none where it gave none.
    pub when: Option<String>,
}

/// The bytes at `url`, if it is allowed, and when the server says it last changed them; none where it has not changed them since
/// `since`, that same word of its own from another time.
///
/// # Errors
///
/// Nobody answered, or with an error.
pub fn newer(url: &str, since: Option<&str>) -> Result<Option<Changed>, NetError> {
    if !allowed(url) {
        return Err(NetError::Refused(url.to_string()));
    }
    let (mut bytes, mut said) = (Vec::new(), Said::default());
    let took = asked(url, (None, since), &mut said, &mut |_, piece| {
        bytes.extend_from_slice(piece);
        Ok(())
    });
    match took {
        Ok(_) => Ok(Some(Changed { bytes, when: said.modified })),
        Err(NetError::Status(304)) => Ok(None),
        Err(why) => Err(why),
    }
}

/// What a server says beside its answer.
#[derive(Debug, Default)]
struct Said {
    /// How long it asks to be left alone, with an error.
    wait: Option<Duration>,
    /// When what it answered with last changed (`Last-Modified`).
    modified: Option<String>,
}

/// The one request every other is made through, by `agent`, of an address its caller has judged ([`allowed`],
/// [`releases::installer`], [`speech::model`]): each piece of the answer, unpacked where it came packed and `most` bytes of it
/// then, handed to `on_piece` with the byte of the file it begins at. `from`: an installer's, and asked for from that byte on;
/// `since`: only where it changed after. What the server says beside it is put in `said`.
fn asked_by(
    agent: &Agent,
    most: u64,
    url: &str,
    (from, since): (Option<u64>, Option<&str>),
    said: &mut Said,
    on_piece: OnPiece<'_>,
) -> Result<u16, NetError> {
    let mut request = agent.get(url).config().http_status_as_error(false).build();
    if from.is_some() {
        // A part of a file is a part of it as it is, and no server packs it.
        request = request.config().accept_encoding(AutoHeaderValue::None).build();
    }
    if let Some(from) = from.filter(|from| *from > 0) {
        request = request.header("Range", format!("bytes={from}-"));
    }
    if let Some(since) = since {
        request = request.header("If-Modified-Since", since);
    }
    let response = request.call().map_err(|e| NetError::Failed(live::words(&e, url)))?;
    let status = response.status().as_u16();
    let header = |name: &str| response.headers().get(name).map(|v| String::from_utf8_lossy(v.as_bytes()).into_owned());
    if response.status().is_redirection()
        && let Some(to) = header("location")
    {
        return Err(NetError::Moved(to));
    }
    // Nothing reads a page of an error as a pool.
    if !response.status().is_success() {
        let ms = wait_ms(header("retry-after").as_deref()).and_then(|ms| u64::try_from(ms).ok());
        said.wait = ms.map(Duration::from_millis);
        return Err(NetError::Status(status));
    }
    said.modified = header("last-modified");
    let mut at = match from {
        None => 0,
        Some(from) => download::begins(from, status, header("content-range").as_deref())
            .ok_or_else(|| NetError::Unreadable("another part of the file came than was asked for".to_string()))?,
    };
    let mut reader = response.into_body().into_with_config().limit(most).reader();
    let mut chunk = vec![0; CHUNK];
    loop {
        let n = reader.read(&mut chunk).map_err(|e| NetError::Failed(live::words(&ureq::Error::Io(e), url)))?;
        if n == 0 {
            return Ok(status);
        }
        on_piece(at, &chunk[..n]).map_err(NetError::Stopped)?;
        at += n as u64;
    }
}

/// The same by the agent all but a speech model is asked by.
fn asked(
    url: &str,
    (from, since): (Option<u64>, Option<&str>),
    said: &mut Said,
    on_piece: OnPiece<'_>,
) -> Result<u16, NetError> {
    let most = if from.is_some() { download::MOST } else { MOST };
    asked_by(agent(), most, url, (from, since), said, on_piece)
}

/// How many times a request for words is sent on at the most.
const HOPS: usize = 5;

/// What `get` brings of `url`, or of where that sends on to: only an address that this same call may ask ([`allowed`]), and with nothing
/// but the address, as every request here.
fn followed(url: &str, get: &mut dyn FnMut(&str) -> Result<Vec<u8>, NetError>) -> Result<Vec<u8>, NetError> {
    let mut at = url.to_string();
    for _ in 0..HOPS {
        match get(&at) {
            Err(NetError::Moved(to)) => match sent_on(&at, &to).filter(|to| allowed(to)) {
                Some(to) => at = to,
                None => return Err(NetError::Moved(to)),
            },
            came => return came,
        }
    }
    get(&at)
}

/// Where a page at `from` sends on to: a whole address, or one on the same server; none for any other. A letter of a player's name that
/// may not stand in an address is written as one may.
fn sent_on(from: &str, to: &str) -> Option<String> {
    let to = neue_core::kotlin::trim(to).split('#').next().unwrap_or_default();
    let whole = if to.starts_with('/') && !to.starts_with("//") {
        let host = from.strip_prefix("https://")?.split(['/', '?', '#']).next()?;
        format!("https://{host}{to}")
    } else if to.starts_with("https://") {
        to.to_string()
    } else {
        return None;
    };
    let mut out = String::with_capacity(whole.len());
    for b in whole.bytes() {
        if b.is_ascii_graphic() && !matches!(b, b'"' | b'<' | b'>' | b'\\' | b'^' | b'`' | b'{' | b'|' | b'}') {
            out.push(char::from(b));
        } else {
            out += &format!("%{b:02X}");
        }
    }
    Some(out)
}

/// The words at `url`, and what went wrong said as Kotlin's request says it (`BanlistCenter.get`): a server that answered
/// with an error in its own words, anything else as a failure to reach it.
///
/// Where the server sends whoever asks on to another of its pages, that is read, as Kotlin's request does by itself ([`sent_on`]).
pub fn text(url: &str) -> Result<String, Fault> {
    let bytes = followed(url, &mut get).map_err(|why| {
        let (message, answered) = match why {
            NetError::Status(code) => {
                let reason = ureq::http::StatusCode::from_u16(code).ok().and_then(|status| status.canonical_reason());
                let words = format!("{} answered {code} {}", unreachable::host(url), reason.unwrap_or_default());
                (neue_core::kotlin::trim(&words).to_string(), true)
            }
            NetError::Refused(_) | NetError::Moved(_) | NetError::Stopped(_) => (why.to_string(), true),
            NetError::Failed(why) | NetError::Unreadable(why) => (why, false),
        };
        let kind = if answered { "IllegalStateException" } else { "IOException" };
        Fault { kind: Some(kind.to_string()), message: Some(message), illegal_state: answered, cause: None }
    })?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Every card of the pool, as the Kotlin app reads them: the answer's `data` array, a card at a time, with how many
/// bytes have arrived told as they do. An answer with no cards is an error, so an empty response never replaces a
/// working pool, and one cut short does not read.
pub fn card_pool(on_bytes: &mut dyn FnMut(i64)) -> Result<Vec<Card>, NetError> {
    cards_of(&get_reporting(&format!("{BASE_URL}/cardinfo.php?{POOL_QUERY}"), on_bytes)?)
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

/// Android's certificate verifier made ready, before the first request (`docs/rust/R5.md`, R5.2): the platform verifier
/// asks Android's own trust manager through its Java component, `org.rustls:rustls-platform-verifier`, which it reaches
/// through `env` and the app's `context`. Once a process; later calls change nothing.
#[cfg(target_os = "android")]
pub fn init_android(env: &mut jni::Env<'_>, context: jni::objects::JObject<'_>) -> Result<(), String> {
    rustls_platform_verifier::android::init_with_env(env, context).map_err(|why| why.to_string())
}

/// `checkVersion`: the version the database is at and when it last changed, `checkDBVer.php`'s first row.
pub fn pool_version() -> Result<PoolVersion, NetError> {
    version_of(&get(&format!("{BASE_URL}/checkDBVer.php"))?)
}

/// The version in an answer of `checkDBVer.php`: a list of one, whose `database_version` must name one.
pub fn version_of(bytes: &[u8]) -> Result<PoolVersion, NetError> {
    let rows: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| NetError::Unreadable(e.to_string()))?;
    let row = rows
        .as_array()
        .and_then(|rows| rows.first())
        .ok_or_else(|| NetError::Unreadable("the version request came back empty".into()))?;
    let text = |key: &str| row[key].as_str().unwrap_or_default().to_string();
    let database = text("database_version");
    if neue_core::kotlin::is_blank(&database) {
        return Err(NetError::Unreadable("the version request named no version".into()));
    }
    Ok(PoolVersion { database, updated: text("last_update") })
}

#[cfg(test)]
mod error_tests;
#[cfg(test)]
mod packed_tests;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_preview_s_hosts_over_https_are_asked() {
        assert!(allowed("https://db.ygoprodeck.com/api/v7/cardinfo.php?misc=yes"));
        assert!(allowed("https://images.ygoprodeck.com/images/cards_small/900000001.jpg"));
        assert!(allowed("https://ygoprodeck.com/api/decks/getDecks.php?tournament=tier-2&offset=0"));
        assert!(allowed("https://yugipedia.com/api.php?action=query"));
        let refused = text("https://example.com/").expect_err("no other host");
        assert!(refused.illegal_state && refused.message.expect("said").contains("not one of this app's hosts"));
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

    /// B1593: a player found by a whole name is the page the search sends on to.
    #[test]
    fn a_page_that_sends_on_is_followed_on_the_same_servers_alone() {
        const SEARCH: &str = "https://ygoprodeck.com/tournaments/player-search/?search=lantern";
        let read = |answers: &[(&str, &str)]| {
            let mut asked = Vec::new();
            let came = followed(SEARCH, &mut |url| {
                asked.push(url.to_string());
                let to = answers.iter().find(|(from, _)| *from == url).map(|(_, to)| (*to).to_string());
                to.map_or_else(|| Ok(url.as_bytes().to_vec()), |to| Err(NetError::Moved(to)))
            });
            (came.map(|bytes| String::from_utf8(bytes).expect("words")), asked.len())
        };
        assert!(matches!(read(&[]), (Ok(at), 1) if at == SEARCH));
        for to in ["https://ygoprodeck.com/tournaments/player/x%20y", "/tournaments/player/x y#top"] {
            let page = "https://ygoprodeck.com/tournaments/player/x%20y";
            assert!(matches!(read(&[(SEARCH, to)]), (Ok(at), 2) if at == page), "{to}");
        }
        let accent = read(&[(SEARCH, "/tournaments/player/\u{e9}")]);
        assert!(matches!(accent, (Ok(at), 2) if at.ends_with("/player/%C3%A9")));
        // To no other server, in the clear to none, and with no name or port in it: it is not asked at all.
        for to in [
            "https://example.org/x",
            "http://ygoprodeck.com/x",
            "//example.org/x",
            "https://me:word@ygoprodeck.com/x",
            "https://ygoprodeck.com:8443/x",
            "https://ygoprodeck.com.example.org/x",
            "x",
            "",
        ] {
            assert!(matches!(read(&[(SEARCH, to)]), (Err(NetError::Moved(_)), 1)), "{to}");
        }
        assert!(matches!(read(&[(SEARCH, SEARCH)]), (Err(NetError::Moved(_)), 6)), "round and round is over soon");
    }

    #[test]
    fn a_server_that_is_not_there_is_looked_for_half_a_minute() {
        let timeouts = agent().config().timeouts();
        assert_eq!((timeouts.resolve, timeouts.connect), (Some(REACH), Some(REACH)));
        assert_eq!(timeouts.global, Some(Duration::from_mins(5)));
        assert_eq!(agent().config().timeout_per_read(), Some(Duration::from_secs(30)));
    }

    #[test]
    fn a_version_is_read_off_its_first_row() {
        let version = version_of(br#"[{"database_version":"147.20","last_update":"2026-09-28 00:05:08"}]"#);
        assert_eq!(
            version.expect("read"),
            PoolVersion { database: "147.20".into(), updated: "2026-09-28 00:05:08".into() }
        );
        for wrong in [&b"[]"[..], b"{}", br#"[{"database_version":" "}]"#, br#"[{"last_update":"x"}]"#, b"not json"] {
            assert!(matches!(version_of(wrong), Err(NetError::Unreadable(_))), "{}", String::from_utf8_lossy(wrong));
        }
    }

    #[test]
    fn an_answer_with_no_cards_never_replaces_a_pool() {
        assert!(matches!(cards_of(br#"{"data":[]}"#), Err(NetError::Unreadable(_))));
        assert!(matches!(cards_of(b"not json"), Err(NetError::Unreadable(_))));
    }
}
