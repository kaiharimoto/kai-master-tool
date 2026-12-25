//! `core/present/GuideProfile.kt`: a deck profile's outline from the saved list and what the guide itself says, for a
//! person and for Ai alike. A reason the guide does not give stays missing, and one that may be about another pile or
//! another count is never put on a slide.
//!
//! Parity lane: `profile-guide`.

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::ai::report::book::guide_book::{Block, GuideBook, guide_name_key};
use crate::kotlin::{self, regex::Regex};
use crate::kotlinx::Map;
use crate::present::ai::present_report::{self, word_count};
use crate::present::present_model::{DeckSnapshot, SnapGroup};
use crate::present::profile_plan::{ProfileInputs, ProfilePage, ProfilePlan, ProfilePoint, ZONES, zone_name};
use crate::present::stage::webcam_layout::WebcamZone;
use crate::present::{copies_of, distinct, get, not_blank, put, size, themes};

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern, false)
}

static LINK: LazyLock<Regex> = LazyLock::new(|| regex(r"\[\[([^\]]+)]]"));
static STOP: LazyLock<Regex> = LazyLock::new(|| regex("[\u{3002}\u{ff01}\u{ff1f}]|[.!?](?=\\s|$)"));
static SIDE: LazyLock<Regex> = LazyLock::new(|| {
    // The bare word is the pile only as the whole heading, or beside a word that makes it one: never "Side by side".
    regex(concat!(
        "\\bside(?:[ -]?deck|[ -]?boarding|[ -]?board)\\b|\\bsiding\\b|^(?:the |my |your )?side$|",
        "\\bside (?:plans?|cards?)\\b|^side (?:in|out)\\b|\u{30b5}\u{30a4}\u{30c9}\u{30c7}\u{30c3}\u{30ad}"
    ))
});
static EXTRA: LazyLock<Regex> =
    LazyLock::new(|| regex("\\bextra[ -]?deck\\b|\u{30a8}\u{30af}\u{30b9}\u{30c8}\u{30e9}\u{30c7}\u{30c3}\u{30ad}"));
static MAIN: LazyLock<Regex> =
    LazyLock::new(|| regex("\\bmain[ -]?deck\\b|\u{30e1}\u{30a4}\u{30f3}\u{30c7}\u{30c3}\u{30ad}"));

/// `clean(words, book)`: a guide's words without its links and bold marks, a reference by what it names.
fn clean(words: &str, book: Option<&GuideBook>) -> String {
    let named = |id: &str| {
        let chapters = &book?.chapters;
        let chapter = chapters.iter().find(|c| c.id == id).map(|c| &c.title);
        chapter.or_else(|| chapters.iter().flat_map(|c| &c.sections).find(|s| s.id == id).map(|s| &s.title)).cloned()
    };
    let words = LINK.replace_with(words, |found| {
        let raw = found.group(1);
        if let Some((_, shown)) = raw.split_once('|') {
            shown.to_string()
        } else if let Some(id) = raw.strip_prefix('#') {
            named(id).unwrap_or_else(|| id.to_string())
        } else {
            raw.trim_start_matches('^').to_string()
        }
    });
    kotlin::trim(&words.replace("**", "")).to_string()
}

/// Whether `upto` ends in a word whose stop ends no sentence ("e.g."), and not in one that only ends like it.
fn shortened(upto: &str) -> bool {
    let all = crate::ai::units(upto);
    ["e.g", "i.e", "vs"].iter().any(|word| {
        all.len().checked_sub(word.len()).is_some_and(|at| {
            kotlin::equals_ignore_case(&crate::ai::text_of(&all[at..]), word)
                && !(at > 0 && kotlin::is_letter_or_digit(all[at - 1]))
        })
    })
}

/// `line(quote, limit)`: the whole of it, else its first sentence when that is one, else nothing: never a cut one.
fn line(quote: &str, limit: usize) -> String {
    if kotlin::length(quote) <= limit {
        return quote.to_string();
    }
    let upto = |n: usize| quote.chars().take(n).collect::<String>();
    let ends = STOP.find_all(quote).into_iter().find(|found| {
        let (at, _) = found.units(quote);
        (18..limit).contains(&at) && !shortened(&upto(found.start))
    });
    ends.map_or(String::new(), |found| upto(found.end))
}

/// `Citation`: what the guide says, and where.
#[derive(Debug, Clone)]
struct Citation {
    chapter: String,
    topic: String,
    quote: String,
    zone: Option<&'static str>,
    copies: i32,
    /// Of the roles, whose notes are the Main Deck's by default and not by their heading.
    role: bool,
}

/// `captions(book)`: a deck list's captions by the group or pile they name, less any named twice.
fn captions(book: Option<&GuideBook>) -> HashMap<String, Citation> {
    let mut found: HashMap<String, Vec<Citation>> = HashMap::new();
    for chapter in book.iter().flat_map(|b| &b.chapters) {
        for part in &chapter.sections {
            for block in &part.blocks.0 {
                let Block::Cells(cells) = block else { continue };
                for (label, words) in &cells.captions.0 {
                    let quote = clean(words, book);
                    if !quote.is_empty() {
                        let (chapter, topic) = (chapter.id.clone(), part.id.clone());
                        let citation = Citation { chapter, topic, quote, zone: None, copies: 0, role: false };
                        found.entry(label.clone()).or_default().push(citation);
                    }
                }
            }
        }
    }
    found.retain(|_, sources| sources.len() == 1);
    found.into_iter().filter_map(|(label, mut sources)| Some((label, sources.pop()?))).collect()
}

/// `zoneHint(label)`: the pile a heading is about, when it says one.
fn zone_hint(label: &str) -> Option<&'static str> {
    let name = kotlin::lowercase(kotlin::trim(label));
    if SIDE.contains_match_in(&name) {
        Some(DeckSnapshot::SECTION_SIDE)
    } else if EXTRA.contains_match_in(&name) {
        Some(DeckSnapshot::SECTION_EXTRA)
    } else if MAIN.contains_match_in(&name) {
        Some(DeckSnapshot::SECTION_MAIN)
    } else {
        None
    }
}

/// `index(book)`: what the guide says of each card, by its name's key.
fn index(book: Option<&GuideBook>) -> HashMap<String, Vec<Citation>> {
    let mut notes: HashMap<String, Vec<Citation>> = HashMap::new();
    let Some(guide) = book else { return notes };
    for chapter in &guide.chapters {
        for section in &chapter.sections {
            let zone = zone_hint(&section.title).or_else(|| zone_hint(&chapter.title));
            for block in &section.blocks.0 {
                let Block::CardNotes(block) = block else { continue };
                if block.comparison {
                    continue;
                }
                for c in block.cards.iter().filter(|c| !kotlin::is_blank(&c.note)) {
                    notes.entry(guide_name_key(&c.card)).or_default().push(Citation {
                        chapter: chapter.id.clone(),
                        topic: section.id.clone(),
                        quote: clean(&c.note, book),
                        zone,
                        copies: c.copies,
                        role: false,
                    });
                }
            }
        }
    }
    let main = Some(DeckSnapshot::SECTION_MAIN);
    for c in guide.roles.iter().flat_map(|r| &r.cards).filter(|c| !kotlin::is_blank(&c.note)) {
        let said = notes.entry(guide_name_key(&c.card)).or_default();
        if said.iter().all(|it| it.zone != main) {
            let quote = clean(&c.note, book);
            let (chapter, topic) = (String::new(), String::new());
            said.push(Citation { chapter, topic, quote, zone: main, copies: c.copies, role: true });
        }
    }
    notes
}

/// The one of them, when every other says the same.
fn agreed<'c>(mut of: impl Iterator<Item = &'c Citation>) -> Option<&'c Citation> {
    let first = of.next()?;
    of.all(|c| c.quote == first.quote).then_some(first)
}

/// `select(candidates, zone, zones)`: what is said of a card in this pile: headed by the pile, or unheaded with no other
/// pile left it could be about.
fn select<'c>(candidates: &'c [Citation], zone: &str, zones: &[&str]) -> Option<&'c Citation> {
    if candidates.iter().any(|c| c.zone == Some(zone)) {
        return agreed(candidates.iter().filter(|c| c.zone == Some(zone)));
    }
    let mut remaining = zones.iter().filter(|z| candidates.iter().all(|c| c.role || c.zone != Some(**z)));
    if remaining.next() != Some(&zone) || remaining.next().is_some() {
        return None;
    }
    agreed(candidates.iter().filter(|c| c.zone.is_none()))
}

fn said<'f>(facts: &'f HashMap<String, Vec<Citation>>, name: &str) -> &'f [Citation] {
    facts.get(&guide_name_key(name)).map_or(&[], Vec::as_slice)
}

/// `disputedNotes(data)`: the notes that speak of another count of a card than its pile holds.
pub fn disputed_notes(data: &ProfileInputs<'_>) -> HashMap<(&'static str, i32), String> {
    let facts = index(data.book.as_ref());
    let mut out = HashMap::new();
    for id in data.deck.distinct() {
        let Some(name) = data.name(id) else { continue };
        let zones = data.zones_of(id);
        for zone in &zones {
            let Some(note) = select(said(&facts, name), zone, &zones) else { continue };
            if note.copies > 0 && note.copies != copies_of(data.deck.section(zone), id) {
                out.insert((*zone, id), note.quote.clone());
            }
        }
    }
    out
}

/// `chapter(data, id)`: a guide's chapter as a page, its summary in the notes.
///
/// # Errors
///
/// The guide has no such chapter.
pub fn chapter(data: &ProfileInputs<'_>, id: &str) -> Result<ProfilePage, String> {
    let c = data.chapter(id).ok_or("The selected chapter is no longer available.")?;
    let book = data.book.as_ref();
    let mut names: HashMap<String, i32> = HashMap::new();
    for key in data.deck.distinct() {
        if let Some(name) = data.name(key) {
            names.insert(guide_name_key(name), key);
        }
    }
    let blocks = || c.sections.iter().flat_map(|s| &s.blocks.0);
    let mut cards =
        distinct(blocks().flat_map(Block::cards).filter_map(|name| names.get(&guide_name_key(&name)).copied()));
    cards.truncate(4);
    let mut quote = clean(&c.summary, book);
    if quote.is_empty() {
        let first = blocks().find_map(|b| if let Block::Text(b) = b { Some(&b.text) } else { None });
        quote = first.map(|text| clean(text, book)).unwrap_or_default();
    }
    let title = book.map_or("", |b| b.title.as_str());
    let label = not_blank(&c.part).unwrap_or(title).to_string();
    let page = ProfilePage {
        title: c.title.clone(),
        notes: quote.clone(),
        chapters: vec![c.id.clone()],
        ..ProfilePage::new("row")
    };
    if !cards.is_empty() {
        return Ok(ProfilePage { label, cards, body: line(&quote, 98), ..page });
    }
    let headed = c.sections.iter().map(|s| s.title.as_str()).filter(|t| !kotlin::is_blank(t)).take(4);
    let mut points: Vec<ProfilePoint> = headed.map(ProfilePoint::new).collect();
    if points.is_empty() {
        points.push(ProfilePoint::new(not_blank(&label).unwrap_or(&c.title)));
    }
    Ok(ProfilePage { layout: "index".to_string(), label, points, ..page })
}

/// What an outline is asked for.
#[derive(Debug, Clone)]
pub struct Asked<'a> {
    /// The talk's name.
    pub name: &'a str,
    /// Who speaks.
    pub creator: &'a str,
    /// The look.
    pub theme: &'a str,
    /// Where the camera stands.
    pub camera: &'a str,
    /// Whether each card has a slide of its own.
    pub individual: bool,
    /// The chapters toured at the end.
    pub chapters: &'a [String],
}

impl<'a> Asked<'a> {
    /// Kotlin's defaults for everything but the name.
    #[must_use]
    pub fn new(name: &'a str) -> Self {
        let camera = WebcamZone::BOTTOM_RIGHT;
        Self { name, creator: "", theme: themes::NEUE, camera, individual: true, chapters: &[] }
    }
}

/// Why there is no outline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unmade {
    /// `IllegalArgumentException`.
    Argument(String),
    /// `IllegalStateException`: a card this device's library does not have.
    State(String),
}

/// The outline as it is written, and what each of its slides reads.
struct Outline<'d, 'i> {
    data: &'d ProfileInputs<'i>,
    facts: HashMap<String, Vec<Citation>>,
    captions: HashMap<String, Citation>,
    /// A short form of a printed name, by the name's key.
    aliases: HashMap<String, String>,
    individual: bool,
    pages: Vec<ProfilePage>,
}

/// The short forms the guide's own writer gave, each meaning one card of the deck.
fn aliases(data: &ProfileInputs<'_>) -> HashMap<String, String> {
    let names: Vec<String> =
        data.deck.distinct().into_iter().filter_map(|id| data.name(id)).map(guide_name_key).collect();
    let control = |c: char| matches!(c, '\0'..='\u{1f}' | '\u{7f}'..='\u{9f}');
    let given: Vec<(String, &String, String)> = data
        .book
        .iter()
        .flat_map(|b| &b.card_aliases.0)
        .filter(|(alias, name)| {
            !kotlin::is_blank(alias) && kotlin::length(alias) < kotlin::length(name) && !alias.contains(control)
        })
        .map(|(alias, name)| (guide_name_key(alias), alias, guide_name_key(name)))
        .filter(|(alias, _, name)| !names.contains(alias) && names.contains(name))
        .collect();
    let mut out = HashMap::new();
    for (key, alias, name) in &given {
        if given.iter().filter(|(other, ..)| other == key).count() == 1 {
            out.entry(name.clone()).or_insert_with(|| (*alias).clone());
        }
    }
    out
}

impl Outline<'_, '_> {
    /// Whether a group's caption is about this pile: a group's own in the Main Deck, a pile's own outside it.
    fn captioned(&self, zone: &str, label: &str, section: &str) -> bool {
        let named = |g: &&SnapGroup| g.name == label;
        let groups = &self.data.deck.groups;
        if zone == DeckSnapshot::SECTION_MAIN {
            let whole = label == "Extra Deck" || label == "Side Deck";
            let one = groups.iter().filter(named).count() == 1 && !kotlin::is_blank(section);
            !whole && (groups.is_empty() || one)
        } else {
            !groups.iter().any(|g| named(&g))
        }
    }

    fn group(&mut self, zone: &str, label: &str, cards: &[i32], section: &str) -> Result<(), Unmade> {
        if cards.is_empty() {
            return Ok(());
        }
        let data = self.data;
        let pile = data.deck.section(zone);
        // Long groups in near-equal parts, so nine cards are never eight and one.
        let parts = cards.len().div_ceil(6);
        for (i, shown) in cards.chunks(cards.len().div_ceil(parts)).enumerate() {
            let total = pile.iter().filter(|id| shown.contains(id)).count();
            let printed = |id: i32| data.name(id).map_or_else(|| id.to_string(), String::from);
            let inventory: Vec<String> =
                shown.iter().map(|id| format!("{} \u{d7} {}", copies_of(pile, *id), printed(*id))).collect();
            let inventory = inventory.join("\n");
            let note = self.captions.get(label).filter(|_| i == 0 && self.captioned(zone, label, section));
            let display: Vec<ProfilePoint> = shown
                .iter()
                .map(|id| {
                    let printed = printed(*id);
                    ProfilePoint::new(self.aliases.get(&guide_name_key(&printed)).cloned().unwrap_or(printed))
                })
                .collect();
            let heading = if parts > 1 {
                format!("{}    {} / {parts}", zone_name(zone), i + 1)
            } else {
                zone_name(zone).to_string()
            };
            let explanation = note.map(|n| line(&n.quote, 138)).unwrap_or_default();
            // A caption that does not fit beside the printed names stays whole in the notes.
            let titles: Vec<&str> = display.iter().map(|p| p.title.as_str()).collect();
            let words = word_count(&format!("{heading} {label} {} {explanation}", titles.join(" ")));
            let fits = words.wrapping_add(size(shown.len())) <= present_report::WORDS;
            let body = not_blank(&explanation)
                .filter(|_| fits)
                .map_or_else(|| format!("{total} {}", if total == 1 { "card" } else { "cards" }), String::from);
            self.pages.push(ProfilePage {
                label: heading,
                points: display,
                title: label.to_string(),
                zone: zone.to_string(),
                cards: shown.to_vec(),
                section: if i == 0 { section.to_string() } else { String::new() },
                body,
                notes: note.map_or(inventory.clone(), |n| format!("{}\n\n{inventory}", n.quote)),
                chapters: note.iter().map(|n| n.chapter.clone()).collect(),
                topic: note.map(|n| n.topic.clone()).unwrap_or_default(),
                ..ProfilePage::new("group")
            });
        }
        if self.individual {
            for id in cards {
                let page = self.card(zone, label, *id)?;
                self.pages.push(page);
            }
        }
        Ok(())
    }

    /// One card's own slide.
    fn card(&self, zone: &str, label: &str, id: i32) -> Result<ProfilePage, Unmade> {
        let data = self.data;
        let title = data.name(id).ok_or_else(|| Unmade::State(format!("Missing print {id}")))?;
        let fact = select(said(&self.facts, title), zone, &data.zones_of(id));
        let other = fact.is_some_and(|f| f.copies > 0 && f.copies != copies_of(data.deck.section(zone), id));
        let quote = fact.map_or("", |f| f.quote.as_str());
        Ok(ProfilePage {
            title: title.to_string(),
            label: label.to_string(),
            zone: zone.to_string(),
            cards: vec![id],
            body: if other { String::new() } else { line(quote, 142) },
            notes: quote.to_string(),
            chapters: fact.iter().filter_map(|f| not_blank(&f.chapter)).map(String::from).collect(),
            topic: fact.map(|f| f.topic.clone()).unwrap_or_default(),
            ..ProfilePage::new("card")
        })
    }
}

/// `readingOrder(deck, zone)`: a pile in the order it is told: the Main Deck's groups in theirs, each group's cards in their
/// fitted order and then as the deck lists them, every copy kept beside its first. Any other pile, and a deck laid out as it
/// is, stays as it is listed.
pub(super) fn reading_order(deck: &DeckSnapshot, zone: &str) -> Vec<i32> {
    let ids = deck.section(zone);
    if zone != DeckSnapshot::SECTION_MAIN
        || deck.arrangement == "AS_IS"
        || deck.groups.is_empty() && deck.fitted.is_empty()
    {
        return ids.to_vec();
    }
    let fitted = deck.fitted.iter().filter(|id| ids.contains(id));
    let mut sets = distinct(fitted.chain(ids).copied());
    let groups = deck.ordered();
    sets.sort_by_key(|id| {
        let group = get(&deck.assignments, id);
        group.and_then(|g| groups.iter().rposition(|it| it.id == *g)).unwrap_or(usize::MAX)
    });
    sets.into_iter().flat_map(|id| ids.iter().copied().filter(move |c| *c == id)).collect()
}

/// `outline(data, …)`: the talk in the saved groups' order: a cover, each pile, its groups and its cards, and then the
/// chapters asked for.
///
/// # Errors
///
/// The deck is empty, a chapter is gone, or a card with a slide of its own is not in this device's library.
pub fn outline(data: &ProfileInputs<'_>, asked: &Asked<'_>) -> Result<ProfilePlan, Unmade> {
    let (deck, book) = (&data.deck, data.book.as_ref());
    if deck.is_empty() {
        return Err(Unmade::Argument("The deck is empty.".to_string()));
    }
    let guide = book.map_or("", |b| b.title.as_str());
    let title = not_blank(&deck.name).unwrap_or(asked.name).to_string();
    let lead = clean(book.map_or("", |b| b.big_idea.as_str()), book);
    let mut cover = distinct(deck.main.iter().copied());
    cover.truncate(2);
    let mut out = Outline {
        data,
        facts: index(book),
        captions: captions(book),
        aliases: aliases(data),
        individual: asked.individual,
        pages: vec![ProfilePage {
            title: title.clone(),
            label: asked.creator.to_string(),
            body: line(&lead, 86),
            cards: cover,
            notes: lead,
            credit: guide.to_string(),
            ..ProfilePage::new("cover")
        }],
    };
    for zone in ZONES {
        let pile = deck.section(zone);
        let ids = distinct(reading_order(deck, zone));
        if ids.is_empty() {
            continue;
        }
        let zone_title = zone_name(zone);
        let held = |id: &i32| format!("{} \u{d7} {}", copies_of(pile, *id), data.name(*id).unwrap_or("null"));
        out.pages.push(ProfilePage {
            title: title.clone(),
            zone: zone.to_string(),
            section: zone_title.to_string(),
            label: zone_title.to_string(),
            notes: ids.iter().map(held).collect::<Vec<_>>().join("\n"),
            ..ProfilePage::new("spread")
        });
        if zone == DeckSnapshot::SECTION_MAIN {
            let of = |group: Option<&str>| -> Vec<i32> {
                ids.iter().copied().filter(|id| deck.group_of(*id) == group).collect()
            };
            for g in deck.ordered() {
                out.group(zone, &g.name, &of(Some(&g.id)), &g.name)?;
            }
            out.group(zone, if deck.groups.is_empty() { zone_title } else { "Other cards" }, &of(None), "")?;
        } else {
            out.group(zone, zone_title, &ids, "")?;
        }
    }
    for (i, id) in distinct(asked.chapters).into_iter().enumerate() {
        let section = if i == 0 { guide.to_string() } else { String::new() };
        out.pages.push(ProfilePage { section, ..chapter(data, id).map_err(Unmade::Argument)? });
    }
    let pages = out.pages;
    let mut chapters = Map::default();
    for (id, stamp) in data.stamps.0.iter().filter(|(id, _)| pages.iter().any(|p| p.chapters.contains(id))) {
        put(&mut chapters, id.clone(), stamp.clone());
    }
    Ok(ProfilePlan {
        creator: asked.creator.to_string(),
        theme: asked.theme.to_string(),
        camera: asked.camera.to_string(),
        list_stamp: data.list_stamp.clone(),
        chapters,
        complete: asked.individual,
        ..ProfilePlan::new(deck.deck_id.clone().unwrap_or_default(), asked.name, pages)
    })
}
