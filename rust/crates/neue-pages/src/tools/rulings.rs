//! The web and the rules (`AiHarness`): a page and a search, a card's rulings, Konami's own OCG documents from `YGOrganization`
//! first and then Yugipedia's, and how an archetype plays. Whatever others wrote goes to the model in its envelope.

use std::sync::{Arc, Mutex, PoisonError};

use neue_core::ai::card_words::{self, Resolved};
use neue_core::ai::lint::claim;
use neue_core::ai::rules::{wikitext, ygo_org, yugipedia};
use neue_core::ai::tool_spec;
use neue_core::ai::web::search_results::{self, Hit};
use neue_core::ai::web::{html_text, untrusted, url_guard};
use neue_core::ai::wire::unreachable::{self, Fault};
use neue_core::json::Object;
use neue_core::kotlin;

use super::outside::{Reader, away, refusal};
use super::{Answer, Desk, Group, Reply, must};
use crate::shell::App;

/// The most of a page a model is given.
const MOST: usize = 12_000;

/// The name index as it was last parsed, by the reply it was parsed from.
type LastIndex = Arc<Mutex<Option<(String, Arc<ygo_org::Index>)>>>;

/// The tools that read the web.
#[derive(Default)]
pub(super) struct Outside {
    index: LastIndex,
}

impl Group for Outside {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        let app = &mut *desk.app;
        let field = match name {
            "web_fetch" => "url",
            "web_search" => "query",
            "rulings" => "card",
            "archetype_guide" => "archetype",
            _ => return None,
        };
        let word = match must(i, field) {
            Ok(word) => word,
            Err(why) => return Some(Reply::Threw(why)),
        };
        Some(match name {
            "web_fetch" => fetch(app, word),
            "web_search" => search(app, word.into()),
            "rulings" => self.rulings(app, word, i),
            _ => archetype(app, kotlin::trim(word).into(), tool_spec::strings(i, "sections")),
        })
    }
}

fn answered(_: &mut App, answer: Answer) -> Reply {
    answer.into()
}

fn fetch(app: &mut App, url: &str) -> Reply {
    let u = kotlin::trim(url).to_string();
    // Public https pages only: never this computer, its network, or a cloud's metadata service.
    if let Some(why) = url_guard::refusal(&u) {
        return Answer::fail(why).into();
    }
    let reads = move |web: &Reader<'_>| match web.page(&u) {
        Err(why) => Answer::fail(format!("Could not read {u}. {}", unreachable::of(&u, &why))),
        Ok(body) => {
            let data = kotlin::trim_start(&body).starts_with(['{', '[']);
            let text = if data { html_text::truncate(&body, MOST) } else { html_text::text(&body, MOST) };
            let after = u.split_once("://").map_or(u.as_str(), |(_, rest)| rest);
            let host = after.split('/').next().unwrap_or_default().to_string();
            let title = html_text::title(&body).unwrap_or(host);
            Answer::ok(untrusted::wrap(&u, &text), format!("Read {title}"))
        }
    };
    away(app, "a page", reads, answered)
}

fn search(app: &mut App, query: String) -> Reply {
    let reads = move |web: &Reader<'_>| {
        let q = kotlin::trim(&query);
        let asked = yugipedia::title(q).replace('_', "+");
        let said = web.page(&format!("https://html.duckduckgo.com/html/?q={asked}")).ok();
        let said = said.filter(|page| !search_results::blocked(page));
        let mut hits = said.map(|page| search_results::duck_duck_go(&page, 8)).unwrap_or_default();
        let mut from = "the web";
        if hits.is_empty() {
            // It would not answer a program: the Yu-Gi-Oh! wiki's own search will. It wants every word, so a long query is
            // shortened until something answers.
            let words: Vec<&str> = q.split(' ').filter(|w| !kotlin::is_blank(w)).collect();
            let fewest = words.len().saturating_sub(3).max(1);
            let one = |n: usize| -> Option<Vec<Hit>> {
                let url = yugipedia::search_url(&words[..n].join(" "), 8);
                Some(yugipedia::search_hits(&web.page(&url).ok()?)).filter(|hits| !hits.is_empty())
            };
            hits = (fewest..=words.len()).rev().find_map(one).unwrap_or_default();
            from = "Yugipedia (the web search did not answer)";
        }
        if hits.is_empty() {
            return Answer::fail(format!("Nothing found for \u{201c}{q}\u{201d}."));
        }
        let line = |h: &Hit| format!("- {} \u{2014} {}\n  {}", h.title, h.url, h.snippet);
        let lines = hits.iter().map(line).collect::<Vec<_>>().join("\n");
        let found = untrusted::wrap(&format!("search results: {from}"), &lines);
        Answer::ok(
            format!("Results for \u{201c}{q}\u{201d} from {from}:\n{found}"),
            format!("Searched for \u{201c}{q}\u{201d}: {} results", hits.len()),
        )
    };
    away(app, "a search", reads, answered)
}

fn archetype(app: &mut App, page: String, wanted: Vec<String>) -> Reply {
    let reads = move |web: &Reader<'_>| {
        let url = yugipedia::sections_url(&page);
        let sections = match web.kept(&url, &yugipedia::has_sections) {
            Ok(sections) => sections,
            Err(why) => {
                let why = unreachable::of(&url, &why);
                return Answer::fail(format!("Could not read Yugipedia's page on \u{201c}{page}\u{201d}. {why}"));
            }
        };
        let usual = || ["Playing style", "Combo", "Recommended", "Weakness"].map(String::from).to_vec();
        let wanted = if wanted.is_empty() { usual() } else { wanted };
        let found = yugipedia::section_index(&sections, &wanted);
        if found.is_empty() {
            return Answer::fail(format!(
                "Yugipedia has no {} sections for \u{201c}{page}\u{201d} (is it the archetype's exact name?).",
                wanted.join("/")
            ));
        }
        // Cut to size before it goes in the envelope, so that its end is never cut off.
        let mut read = String::new();
        for (index, title) in found.iter().take(6) {
            let body = web.kept(&yugipedia::parse_url(&page, Some(*index)), &reads_wikitext).ok();
            let body = body.and_then(|b| yugipedia::wikitext_of(&b)).map(|w| wikitext::plain(&w));
            if let Some(body) = body.filter(|b| !kotlin::is_blank(b)) {
                read += &format!("## {title}\n{}\n\n", html_text::truncate(kotlin::trim(&body), 5_000));
            }
        }
        let read = html_text::truncate(kotlin::trim_end(&read), 15_500);
        let titles: Vec<&str> = found.iter().map(|(_, title)| title.as_str()).collect();
        Answer::ok(
            format!(
                "\u{201c}{page}\u{201d} on Yugipedia:\n{}\n{}",
                untrusted::wrap(&format!("Yugipedia: {page}"), &read),
                yugipedia::ATTRIBUTION
            ),
            format!("Read how {page} plays: {}", titles.join(", ")),
        )
    };
    away(app, "an archetype", reads, answered)
}

fn reads_wikitext(json: &str) -> bool {
    yugipedia::wikitext_of(json).is_some()
}

// ---- rulings -------------------------------------------------------------------------------------------------------

/// One source's part of an answer: its words, a few for the line, and whether it read anything.
struct Read {
    text: String,
    summary: String,
    ok: bool,
}

/// What a card's documents at `YGOrganization` are asked with: its name, what was typed, and another card, typed and named.
struct Wanted {
    name: String,
    typed: String,
    with: Option<(String, String)>,
}

/// What they said.
struct Documents {
    index: Arc<ygo_org::Index>,
    card: ygo_org::Card,
    qas: Vec<ygo_org::Qa>,
    total: usize,
    partner: Option<String>,
    note: String,
    unread: usize,
}

impl Outside {
    /// A card's rulings from both sources, each in its own envelope and cut to its share so that neither end is cut off. One
    /// that fails is said, and the other still answers.
    fn rulings(&self, app: &mut App, card: &str, i: &Object) -> Reply {
        let string = |key: &str| tool_spec::string(i, key).map(kotlin::trim);
        let cards = &app.builder.cards;
        let named = |word: &str| match card_words::resolve(word, cards) {
            Resolved::Found { card, .. } => card.name.clone(),
            Resolved::Unknown { .. } => word.to_string(),
        };
        let wanted = Wanted {
            name: kotlin::trim(&named(card)).to_string(),
            typed: kotlin::trim(card).into(),
            with: string("with").map(|w| (w.to_string(), named(w))),
        };
        let which = string("source").map(kotlin::lowercase).unwrap_or_default();
        let (org, wiki) = (which != "yugipedia", which != "ygorg");
        let both = org && wiki;
        let (name, last) = (wanted.name.clone(), self.index.clone());
        let reads = move |web: &Reader<'_>| {
            let documents = org.then(|| documents(web, &last, &wanted));
            let page = wiki.then(|| yugipedia(web, &wanted.name, if both { 6_000 } else { 13_500 }));
            (documents, page)
        };
        away(app, "rulings", reads, move |app, (documents, page)| {
            let ours = documents.map(|d| match d {
                Ok(d) => from_konami(app, &name, &d, if both { 7_500 } else { 13_500 }),
                Err(why) => {
                    let text = format!("YGOrganization (Konami's OCG rulings): {why}");
                    Read { text, summary: String::new(), ok: false }
                }
            });
            let reads: Vec<Read> = ours.into_iter().chain(page).collect();
            let text = reads.iter().map(|r| r.text.as_str()).collect::<Vec<_>>().join("\n\n");
            let read: Vec<&str> = reads.iter().filter(|r| r.ok).map(|r| r.summary.as_str()).collect();
            if read.is_empty() { Answer::fail(text).into() } else { Answer::ok(text, read.join("; ")).into() }
        })
    }
}

fn index(web: &Reader<'_>, last: &LastIndex) -> Result<Arc<ygo_org::Index>, Fault> {
    let known = last.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let readable = |body: &str| known.as_ref().is_some_and(|(seen, _)| seen == body) || ygo_org::index(body).is_ok();
    let body = web.kept(ygo_org::INDEX_URL, &readable)?;
    if let Some((_, index)) = known.filter(|(seen, _)| *seen == body) {
        return Ok(index);
    }
    let index = Arc::new(ygo_org::index(&body).map_err(|why| refusal(&why))?);
    *last.lock().unwrap_or_else(PoisonError::into_inner) = Some((body, index.clone()));
    Ok(index)
}

fn card_of(web: &Reader<'_>, id: i32) -> Result<ygo_org::Card, Fault> {
    let body = web.kept(&ygo_org::card_url(id), &|b| ygo_org::card(b).is_ok())?;
    ygo_org::card(&body).map_err(|why| refusal(&why))
}

/// Konami's documentation of one card: the name index, the card, and at most eight of its Q&As, the newest, or only those it
/// shares with another card named. Only what the question needs, as the site asks.
fn documents(web: &Reader<'_>, last: &LastIndex, wanted: &Wanted) -> Result<Documents, String> {
    let index = index(web, last)
        .map_err(|why| format!("could not read its card index. {}", unreachable::of(ygo_org::INDEX_URL, &why)))?;
    let name = &wanted.name;
    let id = index.id(name).or_else(|| index.id(&wanted.typed));
    let id = id.ok_or_else(|| format!("its database has no card named \u{201c}{name}\u{201d}."))?;
    let card = card_of(web, id).map_err(|why| {
        format!("could not read \u{201c}{name}\u{201d}. {}", unreachable::of(&ygo_org::card_url(id), &why))
    })?;
    let mut mine: Vec<i32> = Vec::new();
    for qa in &card.qa_ids {
        if !mine.contains(qa) {
            mine.push(*qa);
        }
    }
    let (mut partner, mut shared, mut note) = (None, None, String::new());
    if let Some((typed, other)) = &wanted.with {
        let found = index.id(other).or_else(|| index.id(typed)).and_then(|id| card_of(web, id).ok());
        if let Some(found) = found {
            partner = Some(found.name.unwrap_or_else(|| other.clone()));
            shared = Some(found.qa_ids);
        } else {
            note = format!(
                "(\u{201c}{typed}\u{201d} is not a card YGOrganization's database could find, so the newest Q&As are given instead.)\n"
            );
        }
    }
    let ids = ygo_org::pick(&card.qa_ids, shared.as_deref(), ygo_org::MAX_QAS);
    let total = mine.iter().filter(|qa| shared.as_ref().is_none_or(|s| s.contains(qa))).count();
    let one = |id: &i32| {
        let body = web.kept(&ygo_org::qa_url(*id), &|b| ygo_org::qa(b).is_ok()).ok()?;
        ygo_org::qa(&body).ok()
    };
    let read: Vec<Option<ygo_org::Qa>> = ids.iter().map(one).collect();
    let unread = read.iter().filter(|qa| qa.is_none()).count();
    Ok(Documents { index, card, qas: read.into_iter().flatten().collect(), total, partner, note, unread })
}

fn from_konami(app: &App, name: &str, d: &Documents, budget: usize) -> Read {
    let pool = &app.builder.cards;
    // A card is named as the app names it where it can be: the index also holds old translations.
    let named = |id: i32| {
        let own = d.card.name.clone().filter(|_| id == d.card.id);
        own.or_else(|| d.index.name(id, |n| pool.by_name(n).is_some()))
    };
    let mut body = ygo_org::text(&d.card, &d.qas, d.total, &named, d.partner.as_deref());
    if d.unread > 0 {
        body += &format!("\n({} Q&As could not be read just now.)", d.unread);
    }
    let text = format!(
        "{}\u{201c}{name}\u{201d}, from YGOrganization:\n{}{}\n{}\n{}",
        claim::KONAMI,
        d.note,
        ygo_org::CAVEAT,
        untrusted::wrap(&format!("YGOrganization: {name}"), &html_text::truncate(&body, budget)),
        ygo_org::ATTRIBUTION
    );
    let shown = d.qas.iter().filter(|qa| qa.status.shown()).count();
    Read { text, summary: format!("Read Konami's OCG notes and {shown} Q&As for {name}"), ok: true }
}

fn yugipedia(web: &Reader<'_>, name: &str, budget: usize) -> Read {
    let gone = |why: String| Read { text: format!("Yugipedia: {why}"), summary: String::new(), ok: false };
    let url = yugipedia::rulings_url(name);
    let json = match web.kept(&url, &reads_wikitext) {
        Ok(json) => json,
        Err(why) => {
            let why = unreachable::of(&url, &why);
            return gone(format!("could not read its rulings for \u{201c}{name}\u{201d}. {why}"));
        }
    };
    let Some(wikitext) = yugipedia::wikitext_of(&json) else {
        return gone(format!("it has no rulings page for \u{201c}{name}\u{201d}."));
    };
    let list = wikitext::rulings(&wikitext);
    if list.is_empty() {
        let text = format!("Yugipedia lists no rulings for \u{201c}{name}\u{201d}.\n{}", yugipedia::ATTRIBUTION);
        return Read { text, summary: "no Yugipedia rulings".into(), ok: true };
    }
    let mut lines: Vec<String> = list.iter().take(40).map(wikitext::Ruling::line).collect();
    if list.len() > 40 {
        lines.push(format!("({} more on the page)", list.len() - 40));
    }
    let read = html_text::truncate(kotlin::trim_end(&lines.join("\n")), budget);
    let text = format!(
        "{}\u{201c}{name}\u{201d}, each with its section (TCG or OCG) and source:\n{}\n{}",
        claim::YUGIPEDIA,
        untrusted::wrap(&format!("Yugipedia rulings: {name}"), &read),
        yugipedia::ATTRIBUTION
    );
    Read { text, summary: format!("{} Yugipedia rulings for {name}", list.len()), ok: true }
}
