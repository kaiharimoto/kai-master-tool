//! The web Ai may read (`neue/ai/AiHarness.kt`, its web half, and `UrlGuard.get`): one page at a time, and a search. Which
//! addresses may be asked is `neue-core`'s to say ([`url_guard::refusal`]), of every place a page sends on to as well; what is
//! read is outside text, and whoever hands it to a model puts it in its envelope (`Untrusted.wrap`).

use encoding_rs::{Encoding, UTF_8, UTF_16BE};
use neue_core::ai::rules::yugipedia;
use neue_core::ai::web::search_results::{self, Hit};
use neue_core::ai::web::url_guard;
use neue_core::ai::wire::unreachable::{self, Fault};
use neue_core::kotlin;
use neue_net::live::{self, Ask, Got, Head, Place, Stop};
use std::time::Duration;

/// `UrlGuard.get`'s most redirects.
pub const HOPS: usize = 5;
/// The most of a page that is read, in bytes: more than [`KEPT`] characters are, however many bytes each takes.
const MOST: usize = 8 * 1024 * 1024;
/// `MAX_FETCH`: the most a picture may be, in bytes: a card's art, never a whole site.
pub const PICTURE: usize = 25 * 1024 * 1024;
/// `MAX_BODY`: the most of it that is kept, in UTF-16 units.
pub const KEPT: usize = 2_000_000;

/// What one request brought back.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Page {
    /// Its status.
    pub status: u16,
    /// Where it sends on to, empty when it does not.
    pub location: String,
    /// What it says.
    pub body: String,
}

/// Whoever asks for one address: the network, or a test's own web. It follows nothing itself.
pub type Asks<'a> = &'a mut dyn FnMut(&str) -> Result<Page, Fault>;

/// One address's status, where it sends on to (empty when it does not), and what it holds.
pub type Held<T = Vec<u8>> = (u16, String, T);

/// The network, for a [`page`] or a [`search`]: `stop` ends what is under way.
pub fn network(stop: &Stop) -> impl FnMut(&str) -> Result<Page, Fault> {
    let stop = stop.clone();
    move |url| read(request(Place::Page, url), &stop)
}

/// How a page is asked for: by whoever fetches it, and how long it may take.
#[must_use]
pub fn request(place: Place, url: &str) -> Ask {
    let mut ask = Ask::new(place, url);
    ask.headers = vec![("Accept".to_string(), "text/html,application/json;q=0.9,*/*;q=0.5".to_string())];
    ask.most = MOST;
    ask.raw = true;
    ask.silence = Duration::from_secs(30);
    ask.whole = Duration::from_mins(3);
    ask
}

/// What one request brings back, its letters read by the charset it says they are in.
///
/// # Errors
///
/// Why it brought nothing, or was stopped.
pub fn read(ask: Ask, stop: &Stop) -> Result<Page, Fault> {
    let (head, bytes) = held(ask, stop)?;
    let body = if bytes.is_empty() { String::new() } else { words(&bytes, &head.content_type) };
    Ok(Page { status: head.status, location: head.location, body })
}

/// A request's head, and what came after it: nothing of one that sends on.
fn held(ask: Ask, stop: &Stop) -> Result<(Head, Vec<u8>), Fault> {
    let mut coming = live::ask(ask, stop);
    let ended = |got| if let Got::Failed(why) = got { why } else { refusal("Stopped.") };
    let head = match coming.got() {
        Got::Head(head) => head,
        other => return Err(ended(other)),
    };
    // Only where it sends on is read of one that does.
    let bytes = if sends_on(head.status, &head.location) { Vec::new() } else { coming.bytes().map_err(ended)? };
    Ok((head, bytes))
}

fn sends_on(status: u16, location: &str) -> bool {
    (300..400).contains(&status) && !kotlin::is_blank(location)
}

/// `bodyAsText`: by the charset the page's `Content-Type` names, and as UTF-8 when it names none or one nobody knows.
fn words(bytes: &[u8], content_type: &str) -> String {
    let named = content_type.split(';').skip(1).find_map(|part| {
        let (name, value) = part.split_once('=')?;
        kotlin::trim(name).eq_ignore_ascii_case("charset").then(|| kotlin::trim(value).trim_matches('"'))
    });
    let named = named.unwrap_or_default().to_ascii_lowercase();
    if matches!(named.as_str(), "iso-8859-1" | "iso8859-1" | "iso8859_1" | "iso_8859-1" | "latin1" | "l1") {
        // Each byte is its own letter: what a browser reads instead is another's (windows-1252).
        return bytes.iter().copied().map(char::from).collect();
    }
    match Encoding::for_label(named.as_bytes()) {
        Some(encoding) if encoding != UTF_8 => {
            let encoding = if named == "utf-16" { UTF_16BE } else { encoding };
            encoding.decode(bytes).0.into_owned()
        }
        _ => kotlin::decode_to_string(bytes),
    }
}

/// `UrlGuard.get(client, url)`, and the page's words when it answers with one: every place it is sent on to is asked of
/// [`url_guard::refusal`] before it is asked for itself.
///
/// # Errors
///
/// Why it was not read, for [`unreachable::of`] to put in words.
pub fn page(asks: Asks<'_>, url: &str) -> Result<String, Fault> {
    let mut asks = |at: &str| asks(at).map(|page| (page.status, page.location, page.body));
    followed(&mut asks, url).map(kept)
}

/// How a picture is asked for: as a page is, for a kind Skia reads before any other, and a byte more than it may be.
#[must_use]
pub fn picture_request(place: Place, url: &str) -> Ask {
    let mut ask = request(place, url);
    let kinds = "image/png,image/jpeg,image/webp,image/gif,image/*;q=0.5";
    ask.headers = vec![("Accept".to_string(), kinds.to_string())];
    ask.most = PICTURE + 1;
    ask
}

/// What one request for a picture brings back.
///
/// # Errors
///
/// Why it brought nothing, or was stopped.
pub fn read_picture(ask: Ask, stop: &Stop) -> Result<Held, Fault> {
    held(ask, stop).map(|(head, bytes)| (head.status, head.location, bytes))
}

/// `fetchPicture`, of an address on the web: what it holds, whatever that is, every place it is sent on to asked of
/// [`url_guard::refusal`] as a page's is. Kotlin asked a plain `http` one as well, and followed wherever it was sent.
///
/// # Errors
///
/// Why it was not read. One larger than [`PICTURE`] is refused: cut off there it would be half a picture.
pub fn picture(asks: &mut dyn FnMut(&str) -> Result<Held, Fault>, url: &str) -> Result<Vec<u8>, Fault> {
    let bytes = followed(asks, url)?;
    if bytes.len() > PICTURE {
        return Err(refusal(&format!("It is larger than {} MB.", PICTURE / (1024 * 1024))));
    }
    Ok(bytes)
}

/// What `url` holds, or the place it sends on to, each place asked of [`url_guard::refusal`] before it is asked for.
fn followed<T>(asks: &mut dyn FnMut(&str) -> Result<Held<T>, Fault>, url: &str) -> Result<T, Fault> {
    let mut at = kotlin::trim(url).to_string();
    for _ in 0..=HOPS {
        if let Some(why) = url_guard::refusal(&at) {
            return Err(refusal(&why));
        }
        let (status, location, holds) = asks(&at)?;
        if sends_on(status, &location) {
            at = sent_on(&at, &location);
            continue;
        }
        if !(200..300).contains(&status) {
            let said = format!("{} answered {status} {}", unreachable::host(&at), live::reason(status));
            return Err(refusal(&said));
        }
        return Ok(holds);
    }
    Err(refusal(&format!("Too many redirects from \u{201c}{url}\u{201d}.")))
}

/// `search(query)`: what was found, and by whom; none when nobody answered with anything.
pub fn search(asks: Asks<'_>, query: &str) -> Option<(Vec<Hit>, &'static str)> {
    let q = kotlin::trim(query);
    let asked = yugipedia::title(q).replace('_', "+");
    let said = page(asks, &format!("https://html.duckduckgo.com/html/?q={asked}")).ok();
    let hits = said.filter(|page| !search_results::blocked(page)).map(|page| search_results::duck_duck_go(&page, 8));
    if let Some(hits) = hits.filter(|hits| !hits.is_empty()) {
        return Some((hits, "the web"));
    }
    // It would not answer a program: the Yu-Gi-Oh! wiki's own search will. It wants every word, so a long query is
    // shortened until something answers.
    let words: Vec<&str> = q.split(' ').filter(|w| !kotlin::is_blank(w)).collect();
    let fewest = words.len().saturating_sub(3).max(1);
    (fewest..=words.len()).rev().find_map(|n| {
        let hits = yugipedia::search_hits(&page(asks, &yugipedia::search_url(&words[..n].join(" "), 8)).ok()?);
        (!hits.is_empty()).then_some((hits, "Yugipedia (the web search did not answer)"))
    })
}

fn kept(mut body: String) -> String {
    let mut units = 0;
    let past = body.char_indices().find(|(_, c)| {
        units += c.len_utf16();
        units > KEPT
    });
    if let Some((at, _)) = past {
        body.truncate(at);
    }
    body
}

fn refusal(why: &str) -> Fault {
    Fault {
        kind: Some("IllegalStateException".to_string()),
        message: Some(why.to_string()),
        illegal_state: true,
        cause: None,
    }
}

/// Where a page sends on to: its `Location` against the page's own address, as RFC 3986 has it. The query is the new
/// address's own or there is none: what was asked of one place is never sent to the next. So has Kotlin's `UrlGuard.resolved`, which
/// leaves the fragment and odd letters as they came, where this drops the one and escapes the other.
#[must_use]
pub fn sent_on(from: &str, location: &str) -> String {
    let location = kotlin::trim(location);
    let to = location.split('#').next().unwrap_or_default();
    let (scheme, rest) = from.split_once("://").unwrap_or(("https", from));
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, rest) = rest.split_at(end);
    let path = rest.split(['?', '#']).next().unwrap_or_default();
    let own = to.find([':', '/', '?']).filter(|at| to[*at..].starts_with(':'));
    let whole = if own.is_some() {
        to.to_string()
    } else if to.starts_with("//") {
        format!("{scheme}:{to}")
    } else if to.is_empty() {
        format!("{scheme}://{host}{}", rest.split('#').next().unwrap_or_default())
    } else if to.starts_with('?') {
        format!("{scheme}://{host}{path}{to}")
    } else {
        let (to, query) = to.split_at(to.find('?').unwrap_or(to.len()));
        let folder = if to.starts_with('/') { "" } else { path.rsplit_once('/').map_or("", |(folder, _)| folder) };
        let slash = if to.starts_with('/') { "" } else { "/" };
        format!("{scheme}://{host}{}{query}", without_dots(&format!("{folder}{slash}{to}")))
    };
    escaped(&whole)
}

/// A path with its `.` and `..` worked out.
fn without_dots(path: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut parts = path.split('/').skip(1).peekable();
    while let Some(part) = parts.next() {
        let last = parts.peek().is_none();
        match part {
            "." | ".." => {
                if part == ".." {
                    out.pop();
                }
                if last {
                    out.push("");
                }
            }
            part => out.push(part),
        }
    }
    format!("/{}", out.join("/"))
}

/// An address's path and query as they may be sent: a space, a quote or another script's letter as `%XX`. Its host is left as
/// it is, for [`url_guard::refusal`] to read.
fn escaped(url: &str) -> String {
    let host = url.find("://").map_or(0, |at| at + 3);
    let host = url[host..].find(['/', '?', '#']).map_or(url.len(), |at| host + at);
    let mut out = url[..host].to_string();
    for b in url[host..].bytes() {
        if b.is_ascii_graphic() && !matches!(b, b'"' | b'<' | b'>' | b'\\' | b'^' | b'`' | b'{' | b'|' | b'}') {
            out.push(char::from(b));
        } else {
            out += &format!("%{b:02X}");
        }
    }
    out
}
