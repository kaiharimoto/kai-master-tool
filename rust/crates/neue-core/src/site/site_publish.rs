//! `core/site/SitePublish.kt`: one page, `index.html`, written to a GitHub repository the person's host builds, and only
//! ever by their click. What goes up is the guide as shared: never their notes and highlights, never Heavy Swarm's chapters.
//!
//! Parity lane: `site-publish`.

use super::site_head::ASSETS;
use crate::ai::report::book::book_notes::BookNotes;
use crate::ai::report::book::guide_book::GuideBook;
use crate::ai::swarm::swarm_book;
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlin::regex::Regex;
use crate::kotlinx::{self, Config, Failure, Map};
use crate::kotlinx_class;
use crate::model::card::CardId;
use crate::model::deck::Deck;
use crate::ydk::deck_exports::{base64, unbase64};

kotlinx_class! {
    /// `SiteState`: what this device publishes, kept on it alone: sync, backups and the diagnostics never read it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SiteState {
        /// The repository, `owner/name`.
        "repo" => pub repo: String = String::new(),
        /// The branch the host builds.
        "branch" => pub branch: String = String::from("main"),
        /// The site's own address.
        "address" => pub address: String = String::new(),
        /// The deck whose guide is up; empty when none is.
        "deck" => pub deck: String = String::new(),
        /// That guide's title as it went up.
        "title" => pub title: String = String::new(),
        /// When it went up.
        "publishedAt" => pub published_at: i64 = 0,
        /// The book's own time then.
        "bookAt" => pub book_at: i64 = 0,
        /// The page last written.
        "pageHash" => pub page_hash: String = String::new(),
        /// The mark's files last written.
        "assetsHash" => pub assets_hash: String = String::new(),
        /// Git's hash of each file as this app wrote it.
        "written" => pub written: Map<String, String> = Map::default(),
        /// The deck whose list came whole from `YGOPRODeck` and which the person said may go up all the same, and that list. Rust's own:
        /// Kotlin asks nothing here, and leaves it out as it writes.
        "allowed" => pub allowed: String = String::new(),
        /// The deck's list as it went up ([`listed`]), which the page draws and works its odds out from; empty for one that went up before this was
        /// kept. Rust's own, as `allowed` is.
        "list" => pub list: String = String::new(),
    }
}

/// `SitePublish.STATE`.
pub const STATE: &str = "site/site.json";
/// `SitePublish.TOKEN`: what the secret store keeps the token under.
pub const TOKEN: &str = "site:github";
/// `SitePublish.PAGE`.
pub const PAGE: &str = "index.html";
/// `SitePublish.API`.
pub const API: &str = "https://api.github.com";
/// `SitePublish.TOKEN_PAGE`.
pub const TOKEN_PAGE: &str = "https://github.com/settings/personal-access-tokens/new";
/// `SitePublish.TAKE_DOWN`: that commit's words.
pub const TAKE_DOWN: &str = "Take the guide down";
/// `SitePublish.PLACEHOLDER`: what stands at the address while no guide is up.
pub const PLACEHOLDER: &str = include_str!("placeholder.html");

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// `SitePublish.bookFor(book)`: Heavy Swarm's chapters stay home.
#[must_use]
pub fn book_for(book: &GuideBook) -> GuideBook {
    swarm_book::shared(book)
}

/// `SitePublish.NOTES`: the page is drawn with none of the person's.
#[must_use]
pub fn notes() -> BookNotes {
    BookNotes::default()
}

/// `SitePublish.repoProblem(repo)`.
#[must_use]
pub fn repo_problem(repo: &str) -> Option<&'static str> {
    if kotlin::is_blank(repo) {
        return Some("Type the repository as owner/name.");
    }
    let shape = Regex::new("[A-Za-z0-9](?:[A-Za-z0-9-]{0,38})/[A-Za-z0-9._-]{1,100}", false);
    let whole = shape.matches(repo) && !repo.ends_with("/.") && !repo.ends_with("/..");
    (!whole).then_some("The repository is owner/name, like your-name/my-site.")
}

/// `SitePublish.repoOf(typed)`: a pasted address as its `owner/name`.
#[must_use]
pub fn repo_of(typed: &str) -> &str {
    let mut of = kotlin::trim(typed);
    for prefix in ["https://", "http://", "github.com/", "www.github.com/"] {
        of = of.strip_prefix(prefix).unwrap_or(of);
    }
    for suffix in ["/", ".git"] {
        of = of.strip_suffix(suffix).unwrap_or(of);
    }
    of
}

/// `SitePublish.branchProblem(branch)`.
#[must_use]
pub fn branch_problem(branch: &str) -> Option<&'static str> {
    if kotlin::is_blank(branch) {
        return Some("Type the branch the site is built from.");
    }
    let shape = Regex::new("[A-Za-z0-9._/-]{1,200}", false);
    let whole = shape.matches(branch) && !branch.contains("..") && !branch.starts_with('/') && !branch.ends_with('/');
    (!whole).then_some("That is not a branch name.")
}

/// `SitePublish.contentsUrl(repo, path, branch)`.
#[must_use]
pub fn contents_url(repo: &str, path: &str, branch: Option<&str>) -> String {
    let at = branch.map(|b| format!("?ref={b}")).unwrap_or_default();
    format!("{API}/repos/{repo}/contents/{path}{at}")
}

/// `SitePublish.headers(token)`.
#[must_use]
pub fn headers(token: &str) -> [(&'static str, String); 4] {
    [
        ("Authorization", format!("Bearer {token}")),
        ("Accept", "application/vnd.github+json".to_string()),
        ("X-GitHub-Api-Version", "2022-11-28".to_string()),
        ("User-Agent", "Neue-Master-Tool".to_string()),
    ]
}

/// `SitePublish.putBody(message, page, branch, sha)`: what writes a file, over `sha` when one is there.
#[must_use]
pub fn put_body(message: &str, page: &[u8], branch: &str, sha: Option<&str>) -> String {
    let mut out = Object::default();
    out.put("message", Element::string(message));
    out.put("content", Element::string(base64(page)));
    out.put("branch", Element::string(branch));
    if let Some(sha) = sha {
        out.put("sha", Element::string(sha));
    }
    json::to_text(&Element::Object(out))
}

/// `SitePublish.message(title)`: the commit's words.
#[must_use]
pub fn message(title: &str) -> String {
    let title = if kotlin::is_blank(title) { "untitled" } else { title };
    format!("Publish the guide: {}", crate::ai::take(title, 120))
}

/// A text, number or Boolean in an answer; none for a null.
fn field(body: &str, key: &str) -> Option<String> {
    match json::parse_strict(body).ok()?.as_object()?.get(key)? {
        Element::Primitive { content, .. } => Some(content.clone()),
        _ => None,
    }
}

/// `SitePublish.shaIn(body)`: what an update of the file must name.
#[must_use]
pub fn sha_in(body: &str) -> Option<String> {
    field(body, "sha").filter(|s| !kotlin::is_blank(s))
}

/// `SitePublish.textIn(body)`: a small file's text in an answer.
#[must_use]
pub fn text_in(body: &str) -> Option<String> {
    let mut content = field(body, "content")?;
    content.retain(|c| !kotlin::is_whitespace_char(c));
    unbase64(&content).map(|bytes| kotlin::decode_to_string(&bytes))
}

/// `SitePublish.addressFrom(cname)`: the site's address from its `CNAME` file; empty when that names none.
#[must_use]
pub fn address_from(cname: Option<&str>) -> String {
    let lines = cname.map(kotlin::lines).unwrap_or_default();
    let mut host = lines.into_iter().map(kotlin::trim).find(|l| !l.is_empty()).unwrap_or("");
    for prefix in ["https://", "http://"] {
        host = host.strip_prefix(prefix).unwrap_or(host);
    }
    let host = host.split('/').next().unwrap_or("");
    let plain = |u: u16| kotlin::is_letter_or_digit(u) || u == u16::from(b'.') || u == u16::from(b'-');
    if host.contains('.') && host.encode_utf16().all(plain) { format!("https://{host}") } else { String::new() }
}

/// `SitePublish.shownAt(state)`: where the person reads it.
#[must_use]
pub fn shown_at(state: &SiteState) -> String {
    if kotlin::is_blank(&state.address) { format!("github.com/{}", state.repo) } else { state.address.clone() }
}

/// `SitePublish.failure(status, body, state)`: what GitHub's answer means.
#[must_use]
pub fn failure(status: i32, body: &str, state: &SiteState) -> String {
    let said = field(body, "message").unwrap_or_default();
    let its_words = if kotlin::is_blank(&said) { ".".to_string() } else { format!(": {said}") };
    match status {
        401 => "GitHub refused the token: make a new one (Settings › Sharing & integrations › Published guide)."
            .to_string(),
        403 if kotlin::lowercase(&said).contains("rate limit") => {
            "GitHub's limit on calls was reached: try again in an hour.".to_string()
        }
        403 => {
            format!("The token may not write to {}: give it Contents, read and write, on that repository.", state.repo)
        }
        404 => format!("GitHub found no {} with a branch {}, or the token cannot see it.", state.repo, state.branch),
        409 => "The branch moved while the page was written: press it again.".to_string(),
        422 => format!("GitHub refused the page{its_words}"),
        _ => format!("GitHub answered {status}{its_words}"),
    }
}

/// `SitePublish.FILES`: every file the publisher may ever write.
#[must_use]
pub fn files() -> Vec<&'static str> {
    std::iter::once(PAGE).chain(ASSETS.iter().copied()).collect()
}

/// A path's own in a table of them.
fn of<'a, V>(table: &'a [(String, V)], name: &str) -> Option<&'a V> {
    table.iter().find(|(k, _)| k == name).map(|(_, v)| v)
}

/// `SitePublish.foreign(names, there, state, ours)`: the files in the repository this app did not write and would write
/// over: `there` git's hash of each that is there, `ours` of what would be written.
#[must_use]
pub fn foreign<'n>(
    names: &[&'n str],
    there: &[(String, String)],
    state: &SiteState,
    ours: &[(String, String)],
) -> Vec<&'n str> {
    let not_ours = |name: &&&str| {
        let Some(sha) = of(there, name) else { return false };
        if of(ours, name) == Some(sha) {
            return false;
        }
        match of(&state.written.0, name) {
            Some(known) => sha != known,
            // Written by a build from before each file's hash was kept.
            None if **name == PAGE => kotlin::is_blank(&state.page_hash),
            None => kotlin::is_blank(&state.assets_hash),
        }
    };
    names.iter().filter(not_ours).copied().collect()
}

/// `SitePublish.replacing(foreign)`: the confirm's words for them.
#[must_use]
pub fn replacing(foreign: &[&str]) -> String {
    match foreign {
        [] => String::new(),
        [one] => {
            format!("{one} is in the repository and was not written by this app: publishing replaces it.")
        }
        [most @ .., last] => format!(
            "{} and {last} are in the repository and were not written by this app: publishing replaces them.",
            most.join(", ")
        ),
    }
}

/// `SitePublish.behind(state, bookUpdatedAt)`: whether the book has changed since it went up.
#[must_use]
pub fn behind(state: &SiteState, book_updated_at: i64) -> bool {
    !kotlin::is_blank(&state.deck) && book_updated_at > state.book_at
}

/// A deck's list as [`SiteState::list`] keeps it: the cards of each section by their ids, in no order of the person's.
#[must_use]
pub fn listed(deck: &Deck) -> String {
    let section = |ids: &[CardId]| {
        let mut ids: Vec<i32> = ids.iter().map(|id| id.0).collect();
        ids.sort_unstable();
        ids.iter().map(i32::to_string).collect::<Vec<_>>().join(",")
    };
    [&deck.main, &deck.extra, &deck.side].map(|ids| section(ids)).join("|")
}

/// Whether the deck has other cards, or others of them in a section, than the page that is up was made from. A card under another of its arts is the
/// same (`canonical`); nothing is said of a page that went up before its list was kept.
#[must_use]
pub fn deck_changed(state: &SiteState, deck: &Deck, canonical: &dyn Fn(CardId) -> CardId) -> bool {
    let by_card = |list: &str| -> Vec<Vec<i32>> {
        let section = |ids: &str| {
            let mut ids: Vec<i32> =
                ids.split(',').filter_map(|id| Some(canonical(CardId(id.parse().ok()?)).0)).collect();
            ids.sort_unstable();
            ids
        };
        list.split('|').map(section).collect()
    };
    !kotlin::is_blank(&state.deck) && !state.list.is_empty() && by_card(&state.list) != by_card(&listed(deck))
}

/// The most chapters that [`on_an_older_list`] names.
const NAMED: usize = 8;

/// Said to the person before the guide goes up, of its chapters `older` (by id) that were written on an older list of the deck: each by its place, as
/// the reader numbers them. None where there are none.
#[must_use]
pub fn on_an_older_list(book: &GuideBook, older: &[String]) -> Option<String> {
    let places = book.chapters.iter().enumerate().filter(|(_, c)| older.contains(&c.id));
    let all: Vec<String> = places.map(|(at, _)| format!("Chapter {}", at + 1)).collect();
    let (were, their) = if all.len() == 1 { ("chapter was", "Its") } else { ("chapters were", "Their") };
    let more = all.len().saturating_sub(NAMED);
    let named = all.iter().take(NAMED).cloned().chain((more > 0).then(|| format!("{more} more")));
    let named = named.collect::<Vec<_>>().join(", ");
    (!all.is_empty())
        .then(|| format!("{} {were} written on an older list: {named}. {their} numbers may be old.", all.len()))
}

/// `SitePublish.read(text)`.
#[must_use]
pub fn read(text: Option<&str>) -> SiteState {
    text.and_then(|t| kotlinx::decode(t, &JSON).ok()).unwrap_or_else(|| kotlinx::constant("{}"))
}

/// `SitePublish.write(state)`.
///
/// # Errors
///
/// Never: it holds no decimal.
pub fn write(state: &SiteState) -> Result<String, Failure> {
    kotlinx::encode(state, &JSON)
}
