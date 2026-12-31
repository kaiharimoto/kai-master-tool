//! `core/ai/report/book/GuidePages.kt`: the guide read a page at a time, never cut. A page holds whole blocks, and a
//! chapter's stamp is given only on its last page, so a rewrite that names the stamp was read to the end.
//!
//! Parity lane: `guide-writer`.

use super::book_style;
use super::guide_book::{self, Block, Chapter, GuideBook, Section};
use super::guide_facts;
use super::guide_home::{self, GuideHome};
use crate::ai::web::one_line;
use crate::ai::{text_of, units};
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlinx::{Failure, Map};

/// `GuidePages.PAGE`: a page's room, in UTF-16 units.
pub(crate) const PAGE: i32 = 12_000;

/// A text's length as Kotlin's `Int`.
pub(crate) fn len(text: &str) -> i32 {
    i32::try_from(kotlin::length(text)).unwrap_or(i32::MAX)
}

fn int(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

fn place(n: i32) -> usize {
    usize::try_from(n).unwrap_or(0)
}

/// `GuidePages.stamp(c)`: a short hash of a chapter's whole JSON.
///
/// # Errors
///
/// A block kept as it was that kotlinx cannot write.
pub fn stamp(c: &Chapter) -> Result<String, Failure> {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for unit in guide_book::text_of(c)?.encode_utf16() {
        h = (h ^ u64::from(unit)).wrapping_mul(0x0100_0000_01b3);
    }
    Ok(format!("{h:016x}"))
}

/// `GuidePages.find(book, id)`: the chapter whose id, or else whose title, is `id`.
#[must_use]
pub(crate) fn find<'a>(book: &'a GuideBook, id: &str) -> Option<&'a Chapter> {
    find_at(book, id).and_then(|at| book.chapters.get(at))
}

/// Where [`find`]'s chapter stands.
pub(crate) fn find_at(book: &GuideBook, id: &str) -> Option<usize> {
    book.chapters.iter().position(|c| c.id == id).or_else(|| book.chapters.iter().position(|c| c.titled(id)))
}

/// `GuidePages.Page`: some of a chapter's blocks, and where the next page starts; none on the last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// Its words.
    pub text: String,
    /// The first block's place.
    pub from: i32,
    /// The next page's.
    pub next: Option<i32>,
    /// How many blocks the chapter has.
    pub total: i32,
}

struct Unit<'a> {
    at: usize,
    section: &'a Section,
    block: &'a Block,
    json: Element,
}

fn units_of(c: &Chapter) -> Result<Vec<Unit<'_>>, Failure> {
    let mut out = Vec::new();
    for (at, section) in c.sections.iter().enumerate() {
        for block in &section.blocks.0 {
            out.push(Unit { at, section, block, json: guide_book::tree(block)? });
        }
    }
    Ok(out)
}

/// The blocks from `from` that fit `room` as `size` measures them; at least one, so a page always moves on.
fn page_of<'a, 'b>(
    all: &'a [Unit<'b>],
    from: i32,
    room: i32,
    mut size: impl FnMut(&Unit<'b>) -> i32,
) -> &'a [Unit<'b>] {
    let rest = all.get(place(from)..).unwrap_or(&[]);
    let mut used = 0;
    for (n, u) in rest.iter().enumerate() {
        let more = size(u);
        if n > 0 && used + more > room {
            return &rest[..n];
        }
        used += more;
    }
    rest
}

/// `JsonPrimitive(text).toString()`.
fn quoted(text: &str) -> String {
    json::to_text(&Element::string(text))
}

/// `id.ifBlank { title }`: what a section's blocks are gathered by.
fn section_key(s: &Section) -> &str {
    if kotlin::is_blank(&s.id) { &s.title } else { &s.id }
}

/// `GuidePages.json(c, from, reserve)`: `read_chapter`'s page.
///
/// # Errors
///
/// As [`stamp`].
pub fn json(c: &Chapter, from: i32, reserve: i32) -> Result<Page, Failure> {
    let all = units_of(c)?;
    let total = int(all.len());
    let start = from.clamp(0, total);
    let header = 200 + [&c.id, &c.title, &c.part, &c.summary].iter().map(|t| len(&quoted(t))).sum::<i32>();
    let mut seen: Vec<String> = Vec::new();
    let page = page_of(&all, start, PAGE - header, |u| {
        let key = section_key(u.section);
        let heading = if seen.iter().any(|k| k == key) {
            0
        } else {
            seen.push(key.to_string());
            32 + len(&quoted(&u.section.id)) + len(&quoted(&u.section.title))
        };
        len(&json::to_text(&u.json)) + 1 + heading
    });
    let end = start + int(page.len());
    let last = end >= total;
    let mut groups: Vec<(&str, Vec<&Unit>)> = Vec::new();
    for u in page {
        let key = section_key(u.section);
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, us)) => us.push(u),
            None => groups.push((key, vec![u])),
        }
    }
    let sections = groups
        .iter()
        .map(|(_, us)| {
            let mut o = Object::default();
            o.put("id", Element::string(us[0].section.id.clone()));
            o.put("title", Element::string(us[0].section.title.clone()));
            o.put("blocks", Element::Array(us.iter().map(|u| u.json.clone()).collect()));
            Element::Object(o)
        })
        .collect();
    let mut body = Object::default();
    body.put("id", Element::string(c.id.clone()));
    body.put("title", Element::string(c.title.clone()));
    if !kotlin::is_blank(&c.part) {
        body.put("part", Element::string(c.part.clone()));
    }
    body.put("summary", Element::string(c.summary.clone()));
    body.put("sections", Element::Array(sections));
    let shown = if page.is_empty() {
        format!("end of {total} blocks")
    } else {
        format!("blocks {}\u{2013}{end} of {total}", start + 1)
    };
    body.put("page", Element::string(shown));
    let next_from = |mut body: Object| {
        body.put("next_from", Element::literal(end.to_string()));
        json::to_text(&Element::Object(body))
    };
    if !last {
        return Ok(Page { text: next_from(body), from: start, next: Some(end), total });
    }
    let mut whole = body.clone();
    whole.put("base", Element::string(stamp(c)?));
    let text = json::to_text(&Element::Object(whole));
    if reserve > 0 && !page.is_empty() && len(&text) + reserve > PAGE {
        // The brief would not fit beside a nearly full last page: the stamp comes with it on one more read.
        return Ok(Page { text: next_from(body), from: start, next: Some(end), total });
    }
    Ok(Page { text, from: start, next: None, total })
}

/// `GuidePages.text(c, from)`: the same page in words.
///
/// # Errors
///
/// As [`stamp`].
pub fn text(c: &Chapter, from: i32) -> Result<Page, Failure> {
    let all = units_of(c)?;
    let total = int(all.len());
    let start = from.clamp(0, total);
    let page = page_of(&all, start, PAGE - 400, |u| len(&words(u)) + 1);
    let end = start + int(page.len());
    let last = end >= total;
    let mut out = format!("# {} [{}]\n", c.title, c.id);
    if start == 0 && !kotlin::is_blank(&c.summary) {
        out.push_str(&c.summary);
        out.push('\n');
    }
    let mut section: Option<usize> = None;
    for u in page {
        if section != Some(u.at) {
            section = Some(u.at);
            out.push_str(&format!("\n## {} [{}]\n", u.section.title, u.section.id));
        }
        out.push_str(&words(u));
        out.push('\n');
    }
    if last {
        out.push_str(&format!("\n[Blocks {}\u{2013}{end} of {total}: the end. base: {}]", start + 1, stamp(c)?));
    } else {
        out.push_str(&format!("\n[Blocks {}\u{2013}{end} of {total}. Continue with from={end}.]", start + 1));
    }
    Ok(Page { text: out, from: start, next: (!last).then_some(end), total })
}

/// `GuidePages.outline(book)`: the book's plan with each chapter's size in characters of words.
///
/// # Errors
///
/// As [`stamp`].
pub fn outline(book: &GuideBook) -> Result<String, Failure> {
    let head = format!("# {}\n{}\n", one_line::joined(&book.title), tagline(book));
    let mut rest = format!("{}\n{}\n", home(book), names(book));
    for (i, c) in book.chapters.iter().enumerate() {
        let us = units_of(c)?;
        let chars: i32 = us.iter().map(|u| len(&words(u))).sum();
        let size = if c.written() {
            format!("{} sections, {} blocks, {chars} characters", c.sections.len(), us.len())
        } else {
            "planned".to_string()
        };
        rest.push_str(&format!("{}. [{}] {} \u{2014} {size}\n", i + 1, c.id, one_line::joined(&c.title)));
    }
    Ok(with_style(book, &head, &rest))
}

/// `head`, the author's private style or how to read it in what room is left, and `rest`; the whole trimmed.
pub(crate) fn with_style(book: &GuideBook, head: &str, rest: &str) -> String {
    let style = book_style::tool_preference(book, PAGE - len(head) - len(rest) - 1);
    kotlin::trim(&format!("{head}{style}\n{rest}")).to_string()
}

/// `GuidePages.home(book)`.
pub(crate) fn home(book: &GuideBook) -> String {
    let state = if book.home.enabled { format!("enabled ({})", book.home.artwork) } else { "off".to_string() };
    format!("Guide home {state}. Use reader_guide read_home for the design or set_front with home to edit it.")
}

/// `GuidePages.names(book)`: the guide's names, or how to read a long list of them.
pub(crate) fn names(book: &GuideBook) -> String {
    let text = name_index(book);
    if len(&text) <= 2_000 {
        format!("Guide names {text}")
    } else {
        format!(
            "Guide names ({} card_aliases, {} archetypes). Use reader_guide outline with for=\"names\".",
            book.card_aliases.0.len(),
            book.archetypes.0.len()
        )
    }
}

fn name_index(book: &GuideBook) -> String {
    let map = |m: &Map<String, String>| {
        let mut o = Object::default();
        for (k, v) in &m.0 {
            o.put(k.clone(), Element::string(v.clone()));
        }
        Element::Object(o)
    };
    let mut o = Object::default();
    o.put("card_aliases", map(&book.card_aliases));
    o.put("archetypes", map(&book.archetypes));
    json::to_text(&Element::Object(o))
}

/// `GuidePages.namesJson(book, from)`.
#[must_use]
pub fn names_json(book: &GuideBook, from: i32) -> String {
    page_json(&name_index(book), from, false)
}

/// `GuidePages.homeJson(home, from)`.
///
/// # Errors
///
/// A setting of the home's that is a number and not finite.
pub fn home_json(home: &GuideHome, from: i32) -> Result<String, Failure> {
    Ok(page_json(&guide_home::write(home)?, from, false))
}

/// `GuidePages.styleJson(book, from)`: the author's private style in plain chunks, every page marked private.
#[must_use]
pub fn style_json(book: &GuideBook, from: i32) -> String {
    page_json(&book.writing_style, from, true)
}

/// Small text as it is; a long one in slices by UTF-16 offset, a pair never split, each page within [`PAGE`] once
/// quoted.
fn page_json(text: &str, from: i32, private: bool) -> String {
    let all = units(text);
    let total = int(all.len());
    if !private && total <= PAGE {
        return text.to_string();
    }
    let boundary = |at: i32| {
        let low = |i: i32| all.get(place(i)).is_some_and(|u| (0xdc00..0xe000).contains(u));
        let high = |i: i32| all.get(place(i)).is_some_and(|u| (0xd800..0xdc00).contains(u));
        if at >= 1 && at < total && low(at) && high(at - 1) { at - 1 } else { at }
    };
    let start = boundary(from.clamp(0, total));
    let mut end = boundary(start + (total - start).min(PAGE - 200));
    loop {
        let mut o = Object::default();
        if private {
            o.put("private_writing_style", Element::literal("true"));
        }
        o.put("from", Element::literal(start.to_string()));
        o.put("chunk", Element::string(text_of(&all[place(start)..place(end)])));
        if end < total {
            o.put("next_from", Element::literal(end.to_string()));
        }
        let json = json::to_text(&Element::Object(o));
        let page = if private { json.replace('<', "\\u003c").replace('>', "\\u003e") } else { json };
        if len(&page) <= PAGE {
            return page;
        }
        end = boundary(start + (end - start) / 2);
    }
}

/// `GuidePages.tagline(book)`.
pub(crate) fn tagline(book: &GuideBook) -> String {
    let t = &book.key_tagline;
    let mut o = Object::default();
    o.put("template", Element::string(t.template.clone()));
    if !kotlin::is_blank(&t.text) {
        o.put("text", Element::string(t.text.clone()));
    }
    if !kotlin::is_blank(&t.value) {
        o.put("value", Element::string(t.value.clone()));
    }
    format!("Key tagline (key_tagline): {}", json::to_text(&Element::Object(o)))
}

/// A block in words: its kind and id, then every string and number it holds.
fn words(u: &Unit) -> String {
    let id = u.block.id();
    if let Block::Cells(b) = u.block
        && guide_facts::has_guide_layout(b)
    {
        let layout = if kotlin::is_blank(&b.layout) { "roles" } else { &b.layout };
        let mut out = format!("- (cells {id}) layout={layout} \u{b7} overview={}", b.overview);
        for (role, caption) in &b.captions.0 {
            out.push_str(&format!("\n  {role} \u{2014} {caption}"));
        }
        return out;
    }
    let mut all: Vec<&str> = Vec::new();
    contents(&u.json, &mut all);
    all.retain(|t| !kotlin::is_blank(t) && *t != id);
    let kind = u.json.as_object().and_then(|o| o.get("type")).and_then(Element::content).unwrap_or("block");
    format!("- ({kind} {id}) {}", all.join(" \u{b7} "))
}

/// Every primitive's text at any depth, the kinds and ids left out.
fn contents<'a>(e: &'a Element, out: &mut Vec<&'a str>) {
    match e {
        Element::Object(o) => {
            o.entries().filter(|(k, _)| *k != "type" && *k != "id").for_each(|(_, v)| contents(v, out));
        }
        Element::Array(items) => items.iter().for_each(|x| contents(x, out)),
        other => out.extend(other.content()),
    }
}

/// `GuidePages.replaceBlock(c, blockId, with)`: `c` with one block replaced, given the same id, or none and why not.
#[must_use]
pub(crate) fn replace_block(c: &Chapter, block_id: &str, with: &Block) -> (Option<Chapter>, String) {
    let mut hit = false;
    let mut next = c.clone();
    for b in next.sections.iter_mut().flat_map(|s| s.blocks.0.iter_mut()) {
        if b.id() == block_id {
            hit = true;
            *b = with.with_id(block_id);
        }
    }
    if hit {
        (Some(next), format!("Replaced block {block_id} in \"{}\".", c.title))
    } else {
        (None, format!("No block {block_id} in \"{}\": read_chapter gives each block's id.", c.title))
    }
}
