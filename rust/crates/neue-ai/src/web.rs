//! The web Ai may read (`neue/ai/AiHarness.kt`, its web half, and `UrlGuard.get`): one page at a time, and a search. Which
//! addresses may be asked is `neue-core`'s to say ([`url_guard::refusal`]), of every place a page sends on to as well; what is
//! read is outside text, and whoever hands it to a model puts it in its envelope (`Untrusted.wrap`).

use neue_core::ai::rules::yugipedia;
use neue_core::ai::web::search_results::{self, Hit};
use neue_core::ai::web::url_guard;
use neue_core::ai::wire::unreachable::{self, Fault};
use neue_core::kotlin;
use neue_net::live::{self, Ask, Got, Place, Stop};

/// `UrlGuard.get`'s most redirects.
pub const HOPS: usize = 5;
/// The most of a page that is read, in bytes.
const MOST: usize = 8 * 1024 * 1024;
/// `MAX_BODY`: the most of it that is kept, in characters.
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

/// The network, for a [`page`] or a [`search`]: `stop` ends what is under way.
pub fn network(stop: &Stop) -> impl FnMut(&str) -> Result<Page, Fault> {
    let stop = stop.clone();
    move |url| {
        let mut ask = Ask::new(Place::Page, url);
        ask.headers = vec![("Accept".to_string(), "text/html,application/json;q=0.9,*/*;q=0.5".to_string())];
        ask.most = MOST;
        ask.silence = std::time::Duration::from_secs(30);
        let mut coming = live::ask(ask, &stop);
        let ended = |got| if let Got::Failed(why) = got { why } else { refusal("Stopped.") };
        let head = match coming.got() {
            Got::Head(head) => head,
            other => return Err(ended(other)),
        };
        // Only where it sends on is read of one that does.
        let body = if head.location.is_empty() { coming.rest(MOST).map_err(ended)? } else { String::new() };
        Ok(Page { status: head.status, location: head.location, body })
    }
}

/// `UrlGuard.get(client, url)`, and the page's words when it answers with one: every place it is sent on to is asked of
/// [`url_guard::refusal`] before it is asked for itself.
///
/// # Errors
///
/// Why it was not read, for [`unreachable::of`] to put in words.
pub fn page(asks: Asks<'_>, url: &str) -> Result<String, Fault> {
    let mut at = kotlin::trim(url).to_string();
    for _ in 0..=HOPS {
        if let Some(why) = url_guard::refusal(&at) {
            return Err(refusal(&why));
        }
        let page = asks(&at)?;
        if (300..400).contains(&page.status) && !kotlin::is_blank(&page.location) {
            at = sent_on(&at, &page.location);
            continue;
        }
        if !(200..300).contains(&page.status) {
            return Err(refusal(&format!("{} answered {}", unreachable::host(&at), page.status)));
        }
        return Ok(kept(page.body));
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

fn kept(body: String) -> String {
    if body.len() <= KEPT { body } else { body.chars().take(KEPT).collect() }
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
/// address's own or there is none: what was asked of one place is never sent to the next. Kotlin's `takeFrom` keeps the last
/// one's (`neue_core::ai::web::redirect`), which the lead decided is not followed here.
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
