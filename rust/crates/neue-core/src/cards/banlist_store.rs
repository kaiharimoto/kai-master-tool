//! `core/cards/BanlistStore.kt`: what a refresh of the lists asks Yugipedia for, what it reads back and what it keeps.
//!
//! The lists are kept in `<data>/banlists/<tcg|ocg>.json`, a cache this device alone holds, read and written as
//! `BanlistCodec` does ([`decode`], [`encode`], through the stored documents' generated shapes); here too are the
//! refresh's arithmetic ([`stale`], [`pages`], [`merge`]) and Yugipedia's addresses and answers.

use std::cmp::Ordering;

use super::banlists::LimitationList;
use crate::ai::rules::yugipedia::{API, title};
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::model::card::Format;

/// `BanlistDoc.VERSION`.
pub const VERSION: i32 = 1;

/// `BanlistPlan.WEEK_MS`: how long a category read or a list still in force is good for.
pub const WEEK_MS: i64 = 7 * 24 * 60 * 60 * 1000;

/// `BanlistDoc`: every list read for a region, what could not be read and why, and when each was read.
#[derive(Debug, Clone)]
pub struct BanlistDoc {
    /// The shape's version; a newer one is still read.
    pub version: i32,
    /// Whose lists.
    pub region: Format,
    /// Every list read, in any order (`BanlistHistory` sorts them).
    pub lists: Vec<LimitationList>,
    /// Pages that could not be read, with why, by title in the order kept: asked for again at the next refresh.
    pub unreadable: Vec<(String, String)>,
    /// When each page was last read (epoch milliseconds), by title in the order kept.
    pub fetched: Vec<(String, i64)>,
    /// When the category was last read whole (epoch milliseconds); 0 never.
    pub checked: i64,
}

impl Default for BanlistDoc {
    fn default() -> Self {
        Self {
            version: VERSION,
            region: Format::Tcg,
            lists: Vec::new(),
            unreadable: Vec::new(),
            fetched: Vec::new(),
            checked: 0,
        }
    }
}

/// `BanlistCodec`'s settings: unknown keys ignored, a value it cannot use taken as its default, every default written.
const CODEC: crate::kotlinx::Config = crate::kotlinx::Config {
    ignore_unknown_keys: true,
    encode_defaults: true,
    coerce_input_values: true,
    ..crate::kotlinx::Config::DEFAULT
};

/// `BanlistCodec.decode`: the document in a cache file, or none for anything that is not one (the caller fetches
/// again).
#[must_use]
pub fn decode(text: &str) -> Option<BanlistDoc> {
    use crate::stored::generated;
    let stored: generated::BanlistDoc = crate::kotlinx::decode(text, &CODEC).ok()?;
    let lists = stored
        .lists
        .into_iter()
        .map(|l| {
            let mut list = LimitationList::new(l.region, &l.title, &l.start, l.end.as_deref(), l.statuses.0);
            list.prev = l.prev;
            list.next = l.next;
            list.inferred = l.inferred.0;
            list
        })
        .collect();
    Some(BanlistDoc {
        version: stored.version,
        region: stored.region,
        lists,
        unreadable: stored.unreadable.0,
        fetched: stored.fetched.0,
        checked: stored.checked,
    })
}

/// `BanlistCodec.encode`.
///
/// # Errors
///
/// None in practice: the document holds no float.
pub fn encode(doc: &BanlistDoc) -> Result<String, crate::kotlinx::Failure> {
    use crate::kotlinx::{Map, Set};
    use crate::stored::generated;
    let stored = generated::BanlistDoc {
        version: doc.version,
        region: doc.region,
        lists: doc
            .lists
            .iter()
            .map(|l| generated::LimitationList {
                region: l.region,
                title: l.title.clone(),
                start: l.start.clone(),
                end: l.end.clone(),
                statuses: Map(l.statuses().to_vec()),
                prev: l.prev.clone(),
                next: l.next.clone(),
                inferred: Set(l.inferred.clone()),
            })
            .collect(),
        unreadable: Map(doc.unreadable.clone()),
        fetched: Map(doc.fetched.clone()),
        checked: doc.checked,
    };
    crate::kotlinx::encode(&stored, &CODEC)
}

/// `BanlistCodec.file`: the document's name under `<data>/banlists/`.
#[must_use]
pub fn file(region: Format) -> String {
    format!("{}.json", region.name().to_ascii_lowercase())
}

/// `BanlistPlan.stale`: whether `doc` is due a refresh: nothing kept, or the category last read a week or more ago.
/// The difference wraps as a `Long` does.
#[must_use]
pub fn stale(doc: Option<&BanlistDoc>, now: i64) -> bool {
    doc.is_none_or(|doc| doc.lists.is_empty() || old(doc.checked, now))
}

/// Read a week or more ago, or in a time still to come: by a clock that was wrong then, and nobody knows when (B577).
fn old(at: i64, now: i64) -> bool {
    at > now || now.wrapping_sub(at) >= WEEK_MS
}

/// `BanlistPlan.pages`: the pages of `titles` (the category, read now) to fetch, given what `doc` keeps; `today` is
/// `yyyy-MM-dd`. A list that has ended is read once; the one in force, again weekly; a page not kept, now.
#[must_use]
pub fn pages(doc: Option<&BanlistDoc>, titles: &[String], today: &str, now: i64) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in titles {
        if out.contains(t) {
            continue;
        }
        let kept = doc.and_then(|doc| doc.lists.iter().rev().find(|list| list.title == *t));
        let due = kept.is_none_or(|list| {
            let current = list.end.as_deref().is_none_or(|end| kotlin::compare(end, today) != Ordering::Less);
            let fetched = doc.and_then(|doc| doc.fetched.iter().find(|(k, _)| k == t)).map_or(0, |(_, at)| *at);
            current && old(fetched, now)
        });
        if due {
            out.push(t.clone());
        }
    }
    out
}

/// A key's value put in its place, or at the end: Kotlin's map `+`.
fn put<V>(map: &mut Vec<(String, V)>, key: &str, value: V) {
    match map.iter_mut().find(|(k, _)| k == key) {
        Some(entry) => entry.1 = value,
        None => map.push((key.to_string(), value)),
    }
}

/// `BanlistPlan.merge`: `doc` with `read` (the lists just read) and `failed` (title, why) folded in. With the whole
/// category in `titles`, a page no longer in it is let go, so a renamed list is not kept twice.
#[must_use]
pub fn merge(
    doc: Option<&BanlistDoc>,
    region: Format,
    titles: Option<&[String]>,
    read: &[LimitationList],
    failed: &[(String, String)],
    now: i64,
) -> BanlistDoc {
    let kept = |title: &str| titles.is_none_or(|titles| titles.iter().any(|t| t == title));
    let mut lists: Vec<(String, LimitationList)> = Vec::new();
    for list in doc.map(|doc| doc.lists.as_slice()).unwrap_or_default() {
        if kept(&list.title) {
            put(&mut lists, &list.title, list.clone());
        }
    }
    for list in read {
        put(&mut lists, &list.title, list.clone());
    }
    let listed = |title: &str| lists.iter().any(|(t, _)| t == title);
    let mut unreadable: Vec<(String, String)> = Vec::new();
    for (title, why) in doc.map(|doc| doc.unreadable.as_slice()).unwrap_or_default() {
        if !listed(title) && kept(title) {
            put(&mut unreadable, title, why.clone());
        }
    }
    for (title, why) in failed {
        if !listed(title) {
            put(&mut unreadable, title, why.clone());
        }
    }
    let mut fetched: Vec<(String, i64)> = Vec::new();
    for (title, at) in doc.map(|doc| doc.fetched.as_slice()).unwrap_or_default() {
        if listed(title) {
            put(&mut fetched, title, *at);
        }
    }
    for list in read {
        put(&mut fetched, &list.title, now);
    }
    BanlistDoc {
        version: VERSION,
        region,
        lists: lists.into_iter().map(|(_, list)| list).collect(),
        unreadable,
        fetched,
        checked: if titles.is_some() { now } else { doc.map_or(0, |doc| doc.checked) },
    }
}

/// `YugipediaLists.BATCH`: pages asked for in one request, MediaWiki's limit for a client that is no bot.
pub const BATCH: usize = 50;

/// `YugipediaLists.category`: the category of `region`'s lists.
#[must_use]
pub fn category(region: Format) -> &'static str {
    match region {
        Format::Tcg => "TCG Advanced Format Forbidden & Limited Lists",
        Format::Ocg => "OCG Forbidden & Limited Lists",
    }
}

/// `YugipediaLists.categoryUrl`: one page of the category's members, from `continue_from` when given.
#[must_use]
pub fn category_url(region: Format, continue_from: Option<&str>) -> String {
    let more = continue_from.map_or_else(String::new, |from| format!("&cmcontinue={}", title(from)));
    format!(
        "{API}?action=query&list=categorymembers&cmtitle=Category:{}&cmnamespace=0&cmlimit=500&format=json{more}",
        title(category(region))
    )
}

/// `YugipediaLists.pagesUrl`: the wikitext of `titles`, one to [`BATCH`] of them; none for any other number, where
/// Kotlin throws.
#[must_use]
pub fn pages_url(titles: &[String]) -> Option<String> {
    (1..=BATCH).contains(&titles.len()).then(|| {
        let joined: Vec<String> = titles.iter().map(|t| title(t)).collect();
        format!("{API}?action=query&prop=revisions&rvprop=content&titles={}&format=json", joined.join("%7C"))
    })
}

/// `YugipediaLists.pageUrl`: the page's address, for citing.
#[must_use]
pub fn page_url(page: &str) -> String {
    format!("https://yugipedia.com/wiki/{}", title(page))
}

/// `YugipediaLists.Members`: a category answer's article titles, and where to carry on from (none at the end).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Members {
    /// The titles kept, in the answer's order.
    pub titles: Vec<String>,
    /// Where the next page starts.
    pub continue_from: Option<String>,
}

/// `contentOrNull` of an element that may be a primitive: its text, none for null or anything else.
fn content(element: Option<&Element>) -> Option<&str> {
    match element {
        Some(Element::Primitive { content, .. }) => Some(content),
        _ => None,
    }
}

/// The answer as an object, when it is JSON (kotlinx's default reader) and an object, and not the API's error.
fn root(answer: &str) -> Option<Object> {
    match json::parse_strict(answer) {
        Ok(Element::Object(root)) if root.get("error").is_none() => Some(root),
        _ => None,
    }
}

/// `YugipediaLists.members`: `answer` read as a category answer, the list pages of a banlist category kept (titles
/// with "Lists" in them). None for an error or anything else.
#[must_use]
pub fn members(answer: &str) -> Option<Members> {
    members_kept(answer, |t| t.contains("Lists"))
}

/// `YugipediaLists.members` with `keep` choosing the titles (every title, for the card categories).
#[must_use]
pub fn members_kept(answer: &str, keep: impl Fn(&str) -> bool) -> Option<Members> {
    let root = root(answer)?;
    let Some(Element::Array(list)) = root.get("query")?.as_object()?.get("categorymembers") else { return None };
    let titles = list
        .iter()
        .filter_map(Element::as_object)
        .filter(|o| o.get("ns").and_then(Element::int_or_null).unwrap_or(0) == 0)
        .filter_map(|o| content(o.get("title")).filter(|t| keep(t)).map(str::to_string))
        .collect();
    let next = content(root.get("continue").and_then(Element::as_object).and_then(|c| c.get("cmcontinue")));
    Some(Members { titles, continue_from: next.map(str::to_string) })
}

/// A revision's text: MediaWiki's `"*"`, else `"content"`, else the same two under `slots.main`.
fn revision_text(revision: &Object) -> Option<String> {
    let main =
        revision.get("slots").and_then(Element::as_object).and_then(|s| s.get("main")).and_then(Element::as_object);
    content(revision.get("*"))
        .or_else(|| content(revision.get("content")))
        .or_else(|| main.and_then(|main| content(main.get("*")).or_else(|| content(main.get("content")))))
        .map(str::to_string)
}

/// `YugipediaLists.pages`: `answer` read as a pages answer, each title with its wikitext, or none for a page that is
/// missing or came back without its text. None for an error or anything else. Both shapes of `pages` are read.
#[must_use]
pub fn pages_answer(answer: &str) -> Option<Vec<(String, Option<String>)>> {
    let root = root(answer)?;
    let pages: Vec<&Element> = match root.get("query")?.as_object()?.get("pages")? {
        Element::Object(pages) => pages.entries().map(|(_, page)| page).collect(),
        Element::Array(pages) => pages.iter().collect(),
        _ => return None,
    };
    let mut out: Vec<(String, Option<String>)> = Vec::new();
    for page in pages.into_iter().filter_map(Element::as_object) {
        let Some(name) = content(page.get("title")) else { continue };
        let revision = match page.get("revisions") {
            Some(Element::Array(revisions)) => revisions.first().and_then(Element::as_object),
            _ => None,
        };
        put(&mut out, name, revision.and_then(revision_text));
    }
    Some(out)
}
