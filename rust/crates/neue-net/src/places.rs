//! What carries a sync's requests to the place the person chose: their own `WebDAV` server, or Google Drive; and what carries
//! the person's guide to the GitHub repository their site is built from. What is asked and
//! what is made of the answer is `neue-core`'s (`sync/web_dav_store.rs`, `sync/cloud_stores.rs`); this opens the connection.
//!
//! Held to, before each request and at each step of one sent on:
//!
//! - **Where.** One place alone: the server whose address the person typed, Google's own two hosts, or GitHub's one. No other host is asked
//!   anything, but that a `GET` sent on may be followed to one, without the password or the token.
//! - **How.** `https`, and plain `http` only on this computer or the local network, where a home's own server is.
//! - **How much and how long.** An answer is read to [`MOST`] bytes and no further, whatever it says of its own length; a
//!   request goes on as long as something of it goes ([`quiet`]), and has [`CONNECT`] to find the server; one is sent on [`HOPS`] times at most.
//! - **What is said.** Only that nothing came back: no address, header or body of a request is in an error or a log.

use std::io::Read;
use std::sync::OnceLock;
use std::time::Duration;

use neue_core::ai::providers::providers::plain_http_allowed;
use neue_core::sync::http::{Answer, Http, Request, Unreached};
use ureq::Agent;
use ureq::http::{Method, Uri};

use crate::quiet;

/// The most an answer may be: a synced file, as a folder's may.
pub const MOST: u64 = 200 * 1024 * 1024;
/// How long to wait for a server to be there.
pub const CONNECT: Duration = Duration::from_secs(30);
/// How many times a request may be sent on.
pub const HOPS: usize = 5;

/// Google's: Drive's files, and where a code becomes a token.
const GOOGLE: [&str; 2] = ["www.googleapis.com", "oauth2.googleapis.com"];

/// GitHub's: a repository's files.
const GITHUB: &str = "api.github.com";

/// `WebDavStore.NOT_ENCRYPTED`: said of an address the password would cross the internet to unencrypted.
const NOT_ENCRYPTED: &str = "Sync has stopped: this server's address is not encrypted, so others could read your password on \
    its way. Change it under Settings \u{203a} Data & offline \u{203a} Device sync to one that starts with https://. A server on \
    your own network can be given by its number, as in http://192.168.1.20, or by its .local name, as in http://nas.local. Your \
    decks and what is on the server stay as they are.";

/// A scheme, a host and a port.
type Origin = (String, String, u16);

/// The way to one place.
pub struct Carrier {
    /// The origins that may be asked, with what is only theirs.
    origins: Vec<Origin>,
    time: Duration,
    silence: Duration,
}

impl Carrier {
    fn to(origins: Vec<Origin>) -> Self {
        Carrier { origins, time: quiet::LONGEST, silence: quiet::SILENCE }
    }

    /// The way to the server at the address the person typed.
    ///
    /// # Errors
    ///
    /// The address is none, holds a name or a password of its own, or is plain `http` to somewhere on the internet: in words.
    pub fn web_dav(address: &str) -> Result<Self, String> {
        let address = neue_core::kotlin::trim(address);
        let origin = address.parse::<Uri>().ok().as_ref().and_then(origin);
        let origin = origin.ok_or("That is not a WebDAV address. It begins with https:// and names your server.")?;
        if !plain_http_allowed(address) {
            return Err(NOT_ENCRYPTED.into());
        }
        Ok(Self::to(vec![origin]))
    }

    /// The way to Google Drive.
    #[must_use]
    pub fn drive() -> Self {
        Self::to(GOOGLE.iter().map(|host| ("https".to_string(), (*host).to_string(), 443)).collect())
    }

    /// The way to a repository's files on GitHub.
    #[must_use]
    pub fn github() -> Self {
        Self::to(vec![("https".to_string(), GITHUB.to_string(), 443)])
    }

    /// The same way, ended after so much `silence`.
    #[must_use]
    pub fn silent(self, silence: Duration) -> Self {
        Self { silence, ..self }
    }

    /// The same way with another time for the whole of each request.
    #[must_use]
    pub fn within(self, time: Duration) -> Self {
        Self { time, ..self }
    }

    /// Whether `url` may be asked, with the password or token.
    fn may(&self, url: &Uri) -> bool {
        origin(url).is_some_and(|origin| self.origins.contains(&origin))
    }

    /// The request itself, the one place that makes one: its status, where it is sent on to, and its body.
    fn once(&self, method: &Method, url: &Uri, request: &Request, trusted: bool) -> Result<Answer, Unreached> {
        let mut asked = ureq::http::Request::builder().method(method).uri(url);
        for (name, value) in headers(request, trusted) {
            asked = asked.header(name, value);
        }
        let agent = agent(url.host().is_some_and(|host| plain_http_allowed(&format!("http://{host}/"))));
        let asked = asked.body(&request.body[..]).map_err(|_| Unreached)?;
        let asked = agent
            .configure_request(asked)
            .timeout_per_read(Some(self.silence))
            .timeout_per_write(Some(self.silence))
            .timeout_global(Some(self.time))
            .build();
        let answer = agent.run(asked).map_err(|_| Unreached)?;
        let status = i32::from(answer.status().as_u16());
        let header = |name| answer.headers().get(name).and_then(|to| to.to_str().ok()).map(str::to_string);
        let (on, retry_after) = (header("location"), header("retry-after"));
        let mut body = Vec::new();
        let mut from = answer.into_body().into_with_config().limit(MOST + 1).reader();
        // One that is longer is not cut and taken for whole.
        from.read_to_end(&mut body).map_err(|_| Unreached)?;
        if body.len() as u64 > MOST { Err(Unreached) } else { Ok(Answer { status, body, retry_after, on }) }
    }
}

impl Http for Carrier {
    fn send(&self, request: &Request) -> Result<Answer, Unreached> {
        let method = Method::from_bytes(request.method.as_bytes()).map_err(|_| Unreached)?;
        let mut url: Uri = request.url.parse().map_err(|_| Unreached)?;
        if !self.may(&url) {
            return Err(Unreached);
        }
        let mut trusted = true;
        for _ in 0..=HOPS {
            let answer = self.once(&method, &url, request, trusted)?;
            let next = answer
                .on
                .as_deref()
                .filter(|_| method == Method::GET && matches!(answer.status, 301 | 302 | 303 | 307 | 308));
            let Some(next) = next else { return Ok(answer) };
            url = sent_on(&url, next).ok_or(Unreached)?;
            // Once it has left the place, what is the place's is not given back to it.
            trusted &= self.may(&url);
            if !trusted && url.scheme_str() != Some("https") {
                // Not followed. That it was sent there is the store's to say, where it is somewhere on the internet.
                return if plain_http_allowed(&url.to_string()) { Err(Unreached) } else { Ok(answer) };
            }
        }
        Err(Unreached)
    }
}

/// What a request is sent with: to a host that is not the place, neither the password nor the token.
fn headers(request: &Request, trusted: bool) -> impl Iterator<Item = (&str, &str)> {
    let kind = request.content_type.as_deref().map(|kind| ("Content-Type", kind));
    let own = request.headers.iter().map(|(name, value)| (*name, value.as_str()));
    own.filter(move |(name, _)| trusted || !name.eq_ignore_ascii_case("authorization")).chain(kind)
}

/// `url`'s origin; none for what is not `http` or `https`, or holds a name or a password.
fn origin(url: &Uri) -> Option<Origin> {
    let scheme = url.scheme_str()?.to_ascii_lowercase();
    let port = match scheme.as_str() {
        "https" => 443,
        "http" => 80,
        _ => return None,
    };
    let authority = url.authority()?;
    if authority.as_str().contains('@') || authority.host().is_empty() || !crate::port_reads(authority) {
        return None;
    }
    Some((scheme, authority.host().to_ascii_lowercase(), authority.port_u16().unwrap_or(port)))
}

/// Where a server sends a request on to: a whole address, or a path on the same server.
fn sent_on(from: &Uri, to: &str) -> Option<Uri> {
    if to.starts_with('/') && !to.starts_with("//") {
        return format!("{}://{}{to}", from.scheme_str()?, from.authority()?).parse().ok();
    }
    let to: Uri = to.parse().ok()?;
    origin(&to).map(|_| to)
}

/// The agents these requests go through: the system's own roots, no redirect followed by itself, and an error's status an
/// answer like any other. One for a server on the local network goes past a proxy, which could not reach it.
fn agent(near: bool) -> &'static Agent {
    static FAR: OnceLock<Agent> = OnceLock::new();
    static NEAR: OnceLock<Agent> = OnceLock::new();
    let made = || {
        let config = Agent::config_builder()
            .tls_config(crate::trust())
            .max_redirects(0)
            .http_status_as_error(false)
            .allow_non_standard_methods(true)
            .timeout_connect(Some(CONNECT))
            .user_agent(crate::USER_AGENT);
        crate::connects(if near { config.proxy(None).build() } else { config.build() })
    };
    if near { NEAR.get_or_init(made) } else { FAR.get_or_init(made) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_place_is_asked() {
        let nas = Carrier::web_dav(" http://192.168.1.20:5005/dav/ ").expect("at home");
        let may = |url: &str| nas.may(&url.parse().expect("an address"));
        assert!(may("http://192.168.1.20:5005/dav/NeueMasterTool/blobs/x"));
        for other in [
            "http://192.168.1.20/dav/",
            "https://192.168.1.20:5005/dav/",
            "http://192.168.1.21:5005/dav/",
            "http://me:word@192.168.1.20:5005/dav/",
            "/dav/",
        ] {
            assert!(!may(other), "{other}");
        }
        assert!(
            Carrier::web_dav("https://Cloud.Example.org/dav")
                .expect("one")
                .may(&"https://cloud.example.org/x".parse().expect("one"))
        );
        for wrong in [
            "",
            "cloud.example.org/dav",
            "ftp://example.org/",
            "https://me:word@example.org/",
            "file:///etc",
            "https://",
            "https://example.org:x/dav",
            "https://[::1]:99999/dav",
        ] {
            let why = Carrier::web_dav(wrong).err().expect(wrong);
            assert!(why.starts_with("That is not a WebDAV address"), "{wrong}: {why}");
        }
        let why = Carrier::web_dav("http://example.org/dav").err().expect("in the clear");
        assert_eq!(why, NOT_ENCRYPTED);
        for refused in
            ["https://example.org/", "https://www.googleapis.com:8443/", "http://www.googleapis.com/", "not one"]
        {
            assert_eq!(Carrier::drive().send(&Request::new("GET", refused.to_string())), Err(Unreached), "{refused}");
        }
    }

    #[test]
    fn the_password_and_the_token_are_the_places_alone() {
        let mut request = Request::new("GET", "https://a.example/x".into()).with("text/plain", Vec::new());
        request.headers = vec![("Authorization", "Basic x".into()), ("Accept", "a".into())];
        let sent = |trusted| headers(&request, trusted).map(|(name, _)| name).collect::<Vec<_>>();
        assert_eq!(sent(true), ["Authorization", "Accept", "Content-Type"]);
        assert_eq!(sent(false), ["Accept", "Content-Type"]);
    }

    #[test]
    fn everything_asked_of_google_is_asked_of_its_two_hosts() {
        use neue_core::sync::cloud_sign_in::{self as sign_in, CloudClient, CloudTokens, DRIVE};
        use neue_core::sync::cloud_stores::GoogleDriveStore;
        use neue_core::sync::sync::SyncStore;
        use std::cell::RefCell;

        /// What was asked, each answered as if nothing were there.
        struct Hears(RefCell<Vec<String>>);
        impl Http for Hears {
            fn send(&self, request: &Request) -> Result<Answer, Unreached> {
                self.0.borrow_mut().push(request.url.clone());
                Ok(Answer {
                    status: 200,
                    body: br#"{"files":[{"id":"i","name":"blobs/a"}]}"#.to_vec(),
                    retry_after: None,
                    on: None,
                })
            }
        }
        let http = Hears(RefCell::default());
        let client = CloudClient { id: "an-id", secret: "" };
        let none: CloudTokens = neue_core::sync::sync::decode("{}").expect("tokens");
        let _ = sign_in::exchange(&http, &DRIVE, &client, "c", "v", 1);
        let _ = sign_in::refresh(&http, &DRIVE, &client, &none, 1);
        let _ = sign_in::account(&http, "a");
        let access = |_: Option<&str>| Ok("a".to_string());
        let place = GoogleDriveStore::new(&http, &access, "");
        let _ = (place.device_stamps(), place.stamps("devices"), place.list("blobs"));
        let _ = (
            place.read("blobs/a"),
            place.write("blobs/a", b"x"),
            place.write("blobs/b", b"x"),
            place.delete("blobs/a"),
        );
        let asked = http.0.into_inner();
        assert!(asked.len() >= 8, "{asked:?}");
        let drive = Carrier::drive();
        for url in &asked {
            assert!(drive.may(&url.parse().expect("an address")), "{url}");
        }
    }

    #[test]
    fn a_guide_goes_to_github_and_nowhere_else() {
        let github = Carrier::github();
        let may = |url: &str| github.may(&url.parse().expect("an address"));
        assert!(may("https://api.github.com/repos/rowan/site/contents/index.html"));
        for other in
            ["http://api.github.com/", "https://api.github.com:8443/", "https://github.com/", "https://example.org/"]
        {
            assert!(!may(other), "{other}");
        }
    }

    #[test]
    fn where_a_request_is_sent_on_to() {
        let from: Uri = "https://a.example:8443/x/y".parse().expect("one");
        let to = |to: &str| sent_on(&from, to).map(|url| url.to_string());
        assert_eq!(to("/z?q=1").as_deref(), Some("https://a.example:8443/z?q=1"));
        assert_eq!(to("https://b.example/z").as_deref(), Some("https://b.example/z"));
        for wrong in ["//b.example/z", "z", "", "ftp://b.example/", "https://me@b.example/"] {
            assert_eq!(to(wrong), None, "{wrong}");
        }
    }
}
